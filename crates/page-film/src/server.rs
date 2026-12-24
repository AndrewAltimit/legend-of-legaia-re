//! The HTTP side: a thread per connection reads requests and hands them to
//! the window's thread, which owns the runtime and answers them in turn.

use anyhow::{Context, Result};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

/// How long the window waits for the page before the film is given up.
const PATIENCE: Duration = Duration::from_secs(180);

pub struct Request {
    /// Without its leading slash.
    pub path: String,
    pub body: Vec<u8>,
    reply: Sender<Vec<u8>>,
}

impl Request {
    pub fn reply(self, a: Vec<u8>) {
        // A page that has gone is noticed by the next wait.
        let _ = self.reply.send(a);
    }
}

pub struct Server {
    calls: Receiver<Request>,
}

impl Server {
    /// Listen on a free local port and write its number to `port_file`.
    pub fn start(port_file: &Path) -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let port = listener.local_addr()?.port();
        let (tx, calls) = channel();
        std::thread::spawn(move || {
            for s in listener.incoming().flatten() {
                let tx = tx.clone();
                std::thread::spawn(move || connection(s, &tx));
            }
        });
        // Written whole under another name first: the driver polls for it.
        let part = port_file.with_extension("part");
        std::fs::write(&part, port.to_string())?;
        std::fs::rename(&part, port_file)?;
        Ok(Self { calls })
    }

    pub fn next(&self) -> Result<Request> {
        self.calls
            .recv_timeout(PATIENCE)
            .context("no word from the page")
    }
}

fn connection(s: TcpStream, tx: &Sender<Request>) -> Option<()> {
    s.set_nodelay(true).ok()?;
    let mut out = s.try_clone().ok()?;
    let mut lines = BufReader::new(s);
    loop {
        let mut first = String::new();
        if lines.read_line(&mut first).ok()? == 0 {
            return None;
        }
        let path = first.split(' ').nth(1)?.trim_start_matches('/').to_string();
        let mut len = 0;
        loop {
            let mut h = String::new();
            lines.read_line(&mut h).ok()?;
            let h = h.trim();
            if h.is_empty() {
                break;
            }
            if let Some((k, v)) = h.split_once(':')
                && k.eq_ignore_ascii_case("content-length")
            {
                len = v.trim().parse().ok()?;
            }
        }
        let mut body = vec![0; len];
        lines.read_exact(&mut body).ok()?;
        let (reply, answer) = channel();
        tx.send(Request { path, body, reply }).ok()?;
        let a = answer.recv().ok()?;
        let mut msg = format!(
            "HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: no-store\r\n\
             Content-Type: application/octet-stream\r\nContent-Length: {}\r\n\r\n",
            a.len()
        )
        .into_bytes();
        msg.extend_from_slice(&a);
        out.write_all(&msg).ok()?;
    }
}

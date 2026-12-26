//! The test control server: a script on the development machine drives the
//! running game over a local socket (`scripts/android/phone.py`).
//!
//! Only a build with the `test-control` feature has it, and no release does
//! (`scripts/ci/check-no-test-control.py` reads the shipped files for
//! [`MARKER`]). It listens on an abstract Unix socket, which no other
//! machine can reach: a phone's is forwarded by `adb forward`, a desktop's
//! is opened by name on the same machine and only when [`SOCKET_ENV`] names
//! it. A peer whose user id is neither this process's own, root nor (on a
//! phone) the debugging shell is turned away.
//!
//! The protocol is one JSON object a line. A request names a command and its
//! arguments, `{"id":7,"cmd":"step","ticks":10}`; the answer carries the id
//! back with `"ok":true` and `"data"`, or `"ok":false` and `"error"`. A
//! picture's answer also has `"bytes":N`, and the N bytes of the PNG follow
//! the line. Nothing a client sends ends the game: what does not parse or
//! does not apply is answered as an error.
//!
//! This module is the socket, the queue and the log; the commands act on the
//! event loop's own thread, in the play window (`window::control_host`) and
//! the launcher. See docs/tooling/android.md#test-control.

use legaia_engine_render::CaptureImage;
use serde_json::{Map, Value, json};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

#[cfg(target_os = "android")]
use std::os::android::net::SocketAddrExt;
#[cfg(target_os = "linux")]
use std::os::linux::net::SocketAddrExt;

/// In every build that has the server, and in the first answer it gives.
pub const MARKER: &str = "legaia-test-control-server";

/// Names the abstract socket a desktop game listens on; unset, it does not.
pub const SOCKET_ENV: &str = "LEGAIA_DIAG_CONTROL_SOCKET";
/// Set to `1`, a desktop game that listens starts with its clock stopped.
pub const FROZEN_ENV: &str = "LEGAIA_DIAG_CONTROL_FROZEN";

/// The socket's name in a test build of the app.
pub const APP_SOCKET: &str = "org.legaiaengine.app.test.control";

/// The longest request line.
const MAX_LINE: u64 = 64 * 1024;
/// How long a request waits for the game unless it says (`timeout_ms`).
const DEFAULT_WAIT: Duration = Duration::from_secs(120);
const MAX_WAIT_MS: u64 = 30 * 60 * 1000;
/// Log lines kept for the `log` command.
const LOG_LINES: usize = 2000;

/// The user id `adbd` connects as.
const SHELL_UID: u32 = 2000;

// --- Requests ----------------------------------------------------------------

/// A request's arguments. Reading one takes it out, so [`Args::finish`] can
/// say which nobody knew.
#[derive(Debug, Default)]
pub struct Args(Map<String, Value>);

impl Args {
    pub fn new(map: Map<String, Value>) -> Self {
        Self(map)
    }

    pub fn opt_str(&mut self, key: &str) -> Result<Option<String>, String> {
        match self.0.remove(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) => Ok(Some(s)),
            Some(Value::Number(n)) => Ok(Some(n.to_string())),
            Some(_) => Err(format!("`{key}` wants a text")),
        }
    }

    pub fn str(&mut self, key: &str) -> Result<String, String> {
        self.opt_str(key)?
            .ok_or_else(|| format!("`{key}` is missing"))
    }

    /// A whole number in `range`.
    pub fn opt_int(
        &mut self,
        key: &str,
        range: std::ops::RangeInclusive<i64>,
    ) -> Result<Option<i64>, String> {
        let v = match self.0.remove(key) {
            None | Some(Value::Null) => return Ok(None),
            Some(v) => v,
        };
        let n = v
            .as_i64()
            .or_else(|| {
                let s = v.as_str()?.trim();
                match s.strip_prefix("0x") {
                    Some(h) => i64::from_str_radix(h, 16).ok(),
                    None => s.parse().ok(),
                }
            })
            .ok_or_else(|| format!("`{key}` wants a whole number"))?;
        if !range.contains(&n) {
            return Err(format!(
                "`{key}` is {n}, outside {}..={}",
                range.start(),
                range.end()
            ));
        }
        Ok(Some(n))
    }

    pub fn int(&mut self, key: &str, range: std::ops::RangeInclusive<i64>) -> Result<i64, String> {
        self.opt_int(key, range)?
            .ok_or_else(|| format!("`{key}` is missing"))
    }

    pub fn opt_bool(&mut self, key: &str) -> Result<Option<bool>, String> {
        match self.0.remove(key) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => on_off(&v)
                .map(Some)
                .ok_or_else(|| format!("`{key}` wants true or false")),
        }
    }

    /// Refuse arguments no one read: a misspelt one must not be ignored.
    pub fn finish(self) -> Result<(), String> {
        if self.0.is_empty() {
            return Ok(());
        }
        let left: Vec<_> = self.0.keys().map(|k| format!("`{k}`")).collect();
        Err(format!("unknown argument {}", left.join(", ")))
    }
}

/// `true` / `"on"` / `1` and their opposites.
pub fn on_off(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::Number(n) => match n.as_i64() {
            Some(0) => Some(false),
            Some(1) => Some(true),
            _ => None,
        },
        Value::String(s) => match s.to_ascii_lowercase().as_str() {
            "on" | "true" | "1" => Some(true),
            "off" | "false" | "0" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

/// What a command answers.
#[derive(Debug, Default)]
pub struct Answer {
    pub data: Value,
    /// Sent after the line as a PNG; encoded off the game's thread.
    pub image: Option<CaptureImage>,
}

impl From<Value> for Answer {
    fn from(data: Value) -> Self {
        Self { data, image: None }
    }
}

/// One request, waiting for the event loop.
pub struct Request {
    pub cmd: String,
    pub args: Args,
    reply: SyncSender<Result<Answer, String>>,
    gone: Arc<AtomicBool>,
}

impl Request {
    pub fn answer(self, r: Result<Answer, String>) {
        let _ = self.reply.send(r);
    }

    /// Nobody waits for the answer any more.
    pub fn abandoned(&self) -> bool {
        self.gone.load(Ordering::Relaxed)
    }
}

/// A request's line, taken apart: its id, its command, its arguments and how
/// long to wait.
fn parse(line: &str) -> Result<(Value, String, Args, Duration), (Value, String)> {
    let v: Value =
        serde_json::from_str(line).map_err(|e| (Value::Null, format!("not JSON: {e}")))?;
    let Value::Object(mut map) = v else {
        return Err((Value::Null, "a request is a JSON object".into()));
    };
    let id = map.remove("id").unwrap_or(Value::Null);
    let Some(Value::String(cmd)) = map.remove("cmd") else {
        return Err((id, "`cmd` is missing".into()));
    };
    let mut args = Args::new(map);
    let wait = match args.opt_int("timeout_ms", 1..=MAX_WAIT_MS as i64) {
        Ok(ms) => ms.map_or(DEFAULT_WAIT, |ms| Duration::from_millis(ms as u64)),
        Err(e) => return Err((id, e)),
    };
    Ok((id, cmd, args, wait))
}

// --- The queue ---------------------------------------------------------------

static QUEUE: OnceLock<Mutex<Receiver<Request>>> = OnceLock::new();

/// The next request for the event loop, if one waits.
pub fn poll() -> Option<Request> {
    let rx = QUEUE.get()?.lock().ok()?;
    while let Ok(r) = rx.try_recv() {
        if !r.abandoned() {
            return Some(r);
        }
    }
    None
}

/// Whether the next game starts with its clock stopped, so that two machines
/// count their ticks from the same one: `play frozen=true`, or
/// [`FROZEN_ENV`] for a desktop game.
static START_FROZEN: AtomicBool = AtomicBool::new(false);

pub fn set_start_frozen(on: bool) {
    START_FROZEN.store(on, Ordering::Relaxed);
}

pub fn start_frozen() -> bool {
    START_FROZEN.load(Ordering::Relaxed) || std::env::var_os(FROZEN_ENV).is_some_and(|v| v != "0")
}

// --- The log -----------------------------------------------------------------

static LOG: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

/// Keep one log line for the `log` command. Called by the logger itself, so
/// it logs nothing.
pub fn note_log(level: log::Level, text: &str) {
    let mut l = LOG.lock().unwrap_or_else(|e| e.into_inner());
    if l.len() >= LOG_LINES {
        l.pop_front();
    }
    l.push_back(format!("[{level}] {text}"));
}

fn log_tail(args: &mut Args) -> Result<Value, String> {
    let n = args.opt_int("lines", 1..=LOG_LINES as i64)?.unwrap_or(100) as usize;
    let grep = args.opt_str("grep")?;
    let l = LOG.lock().unwrap_or_else(|e| e.into_inner());
    let kept: Vec<&String> = l
        .iter()
        .filter(|t| grep.as_ref().is_none_or(|g| t.contains(g.as_str())))
        .collect();
    let from = kept.len().saturating_sub(n);
    Ok(json!({ "lines": kept[from..] }))
}

/// A desktop's logger with the ring behind it.
pub struct Tee(pub env_logger::Logger);

impl log::Log for Tee {
    fn enabled(&self, m: &log::Metadata) -> bool {
        self.0.enabled(m)
    }
    fn log(&self, r: &log::Record) {
        if self.0.matches(r) {
            note_log(r.level(), &format!("{}: {}", r.target(), r.args()));
        }
        self.0.log(r);
    }
    fn flush(&self) {
        self.0.flush();
    }
}

// --- The socket --------------------------------------------------------------

/// Start listening: on [`APP_SOCKET`] in the app, on [`SOCKET_ENV`]'s name on
/// a desktop, where without that variable nothing starts. The first call
/// that finds a name wins.
pub fn start() {
    let name = if cfg!(target_os = "android") {
        APP_SOCKET.to_string()
    } else {
        match std::env::var(SOCKET_ENV) {
            Ok(n) if !n.is_empty() => n,
            _ => return,
        }
    };
    if let Err(e) = start_on(&name) {
        log::error!("test control: @{name}: {e}");
    }
}

/// [`start`] on `name`.
pub fn start_on(name: &str) -> std::io::Result<()> {
    // One queue, one thread, however many windows ask.
    if QUEUE.get().is_some() {
        return Ok(());
    }
    let listener = UnixListener::bind_addr(&SocketAddr::from_abstract_name(name)?)?;
    let (tx, rx) = sync_channel(16);
    if QUEUE.set(Mutex::new(rx)).is_err() {
        return Ok(());
    }
    log::info!("{MARKER}: listening on the local socket @{name}");
    std::thread::Builder::new()
        .name("test-control".into())
        .spawn(move || {
            // One client at a time: two scripts would undo each other.
            for s in listener.incoming() {
                match s {
                    Ok(s) => {
                        if let Err(e) = serve(s, &tx, may_connect) {
                            log::debug!("test control: client gone: {e}");
                        }
                    }
                    Err(e) => {
                        log::warn!("test control: accept: {e}");
                        std::thread::sleep(Duration::from_millis(200));
                    }
                }
            }
        })?;
    Ok(())
}

/// The user id at the other end.
fn peer_uid(s: &UnixStream) -> std::io::Result<u32> {
    let mut cred = libc::ucred {
        pid: 0,
        uid: u32::MAX,
        gid: u32::MAX,
    };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: the descriptor is open for the call and the kernel writes at
    // most `len` bytes into `cred`.
    let r = unsafe {
        libc::getsockopt(
            s.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut cred).cast(),
            &mut len,
        )
    };
    if r != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(cred.uid)
}

/// Whom the server answers: any process on the device can open an abstract
/// socket, so the kernel's word for who is at the other end decides.
fn may_connect(uid: u32) -> bool {
    // SAFETY: reads this process's own id; it cannot fail.
    let own = unsafe { libc::getuid() };
    allowed(uid, own, cfg!(target_os = "android"))
}

/// This process's own user and root; on a phone the debugging shell, which
/// `adb forward` connects as. Every other app has a user of its own.
fn allowed(uid: u32, own: u32, phone: bool) -> bool {
    uid == own || uid == 0 || (phone && uid == SHELL_UID)
}

fn send(
    out: &mut UnixStream,
    id: &Value,
    r: Result<(Value, Vec<u8>), String>,
) -> std::io::Result<()> {
    let (line, bytes) = match r {
        Ok((data, bytes)) if bytes.is_empty() => {
            (json!({"id": id, "ok": true, "data": data}), bytes)
        }
        Ok((data, bytes)) => (
            json!({"id": id, "ok": true, "data": data, "bytes": bytes.len()}),
            bytes,
        ),
        Err(e) => (json!({"id": id, "ok": false, "error": e}), Vec::new()),
    };
    let mut buf = line.to_string().into_bytes();
    buf.push(b'\n');
    buf.extend_from_slice(&bytes);
    out.write_all(&buf)
}

fn serve(
    stream: UnixStream,
    tx: &SyncSender<Request>,
    may: fn(u32) -> bool,
) -> std::io::Result<()> {
    let mut out = stream.try_clone()?;
    let uid = peer_uid(&stream)?;
    if !may(uid) {
        log::warn!("test control: user {uid} turned away");
        return send(&mut out, &Value::Null, Err("not allowed".into()));
    }
    let mut lines = BufReader::new(stream);
    loop {
        let mut line = Vec::new();
        lines
            .by_ref()
            .take(MAX_LINE + 1)
            .read_until(b'\n', &mut line)?;
        if line.is_empty() {
            return Ok(());
        }
        if line.len() as u64 > MAX_LINE {
            // The rest of it would read as requests.
            return send(&mut out, &Value::Null, Err("the line is too long".into()));
        }
        let text = match std::str::from_utf8(&line) {
            Ok(t) if t.trim().is_empty() => continue,
            Ok(t) => t,
            Err(_) => {
                send(&mut out, &Value::Null, Err("not UTF-8".into()))?;
                continue;
            }
        };
        let (id, cmd, args, wait) = match parse(text) {
            Ok(p) => p,
            Err((id, e)) => {
                send(&mut out, &id, Err(e))?;
                continue;
            }
        };
        let r = run(cmd, args, wait, tx);
        send(&mut out, &id, r)?;
    }
}

/// One request: answered here when it needs no game, else by the event loop.
fn run(
    cmd: String,
    mut args: Args,
    wait: Duration,
    tx: &SyncSender<Request>,
) -> Result<(Value, Vec<u8>), String> {
    match cmd.as_str() {
        "ping" => {
            args.finish()?;
            return Ok((
                json!({
                    "server": MARKER,
                    "version": legaia_release_version::VERSION,
                    "pid": std::process::id(),
                }),
                Vec::new(),
            ));
        }
        "log" => {
            let data = log_tail(&mut args)?;
            args.finish()?;
            return Ok((data, Vec::new()));
        }
        "help" => {
            args.finish()?;
            let list: Vec<_> = COMMANDS
                .iter()
                .map(|(c, a, h)| json!({"cmd": c, "args": a, "does": h}))
                .collect();
            return Ok((json!({ "commands": list }), Vec::new()));
        }
        _ if !COMMANDS.iter().any(|(c, ..)| *c == cmd) => {
            return Err(format!("unknown command `{cmd}` (see `help`)"));
        }
        _ => {}
    }
    let (reply, answer) = sync_channel(1);
    let gone = Arc::new(AtomicBool::new(false));
    tx.send(Request {
        cmd,
        args,
        reply,
        gone: gone.clone(),
    })
    .map_err(|_| "the game is gone".to_string())?;
    let a = match answer.recv_timeout(wait) {
        Ok(a) => a?,
        Err(RecvTimeoutError::Timeout) => {
            gone.store(true, Ordering::Relaxed);
            return Err(format!(
                "no answer within {} ms (is the app on the screen?)",
                wait.as_millis()
            ));
        }
        Err(RecvTimeoutError::Disconnected) => return Err("the game dropped the request".into()),
    };
    let png = match &a.image {
        Some(img) => encode_png(img).map_err(|e| format!("PNG: {e}"))?,
        None => Vec::new(),
    };
    Ok((a.data, png))
}

fn encode_png(img: &CaptureImage) -> Result<Vec<u8>, png::EncodingError> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, img.width, img.height);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Fast);
    let mut w = e.write_header()?;
    w.write_image_data(&img.rgba)?;
    w.finish()?;
    Ok(out)
}

/// Every command, its arguments and what it does: the `help` answer, and the
/// list a request is checked against.
pub const COMMANDS: &[(&str, &str, &str)] = &[
    ("ping", "", "the server and its version"),
    ("help", "", "this list"),
    ("log", "lines=100 grep=TEXT", "the last log lines"),
    (
        "state",
        "",
        "screen, scene, tick, party, battle, adapter, surface",
    ),
    ("disc", "path=FILE", "launcher: take this disc image"),
    (
        "play",
        "frozen=true|false",
        "launcher: start the game, its clock stopped from the first tick if asked",
    ),
    ("launcher", "", "leave the game for the launcher (app only)"),
    ("title", "", "back to the title screen"),
    (
        "skip_movie",
        "",
        "end the movie that plays, skippable in the original or not",
    ),
    (
        "new_game",
        "",
        "start a New Game, skipping the rules screen",
    ),
    (
        "scene",
        "label=town01",
        "enter a scene, from the title or in play",
    ),
    (
        "battle",
        "formation=first|ROW|cell:ID,.. seed=N",
        "start a fight where the player stands",
    ),
    (
        "cast",
        "spell=ID caster=0 target=3",
        "the party member casts this at the first command prompt",
    ),
    (
        "monster_cast",
        "seat=N spell=ID",
        "the monster in this battle seat casts this on its next turn",
    ),
    ("auto_battle", "on=true|false", "the party fights by itself"),
    (
        "shop",
        "index=0",
        "open the scene's shop of this number, as its merchant would",
    ),
    (
        "movie",
        "number=N frame=K",
        "play this movie from the field; `frame` holds it on one picture",
    ),
    (
        "tool",
        "name=Fishing step=N",
        "the F12 panel's Tools row of this name: pressed, or stepped left or right first",
    ),
    (
        "panel",
        "page=settings|cheats|scenes|tools|keys down=N",
        "open the F12 panel on a page; no page closes it",
    ),
    ("save", "name=NAME", "keep the running game under a name"),
    ("load", "name=NAME", "load a kept game"),
    ("saves", "", "the kept games"),
    ("party", "members=vahn,noa,gala", "seat a party"),
    (
        "member",
        "slot=0 hp= hp_max= mp= mp_max= ap= spell=ID",
        "set a party member's values",
    ),
    (
        "cheat",
        "key=level|restore|max-ap|seru|arts|gold|coins|item|.. n=N text=TEXT",
        "one row of the Cheats page",
    ),
    ("flag", "flag=N set=true|false", "read or set a story flag"),
    ("rng", "seed=N", "start the random stream here"),
    (
        "press",
        "buttons=Cross+Up ticks=1 gap=1",
        "hold buttons for some ticks, then release",
    ),
    (
        "freeze",
        "",
        "stop the game's clock; the picture stays live",
    ),
    (
        "step",
        "ticks=1 per_frame=1",
        "run exactly this many ticks, frozen before and after",
    ),
    ("resume", "", "let the clock run again"),
    (
        "wait",
        "screen= scene= mode= prompt=true ticks=600 per_frame=1",
        "run until all of these hold",
    ),
    ("options", "", "every setting, its value and its default"),
    (
        "option",
        "name=LABEL value=TEXT",
        "set one setting; not kept past this game",
    ),
    ("toggles", "", "what darkens or draws under the characters"),
    (
        "toggle",
        "name=NAME on=true|false",
        "turn one of them on or off",
    ),
    (
        "shot",
        "source=presented|offscreen",
        "the picture as a PNG: the display's own, or drawn again",
    ),
    (
        "perf",
        "frames=120 gpu=false",
        "frame times over the next frames, or GPU pass times, which slow the frames down",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: Value) -> Args {
        match v {
            Value::Object(m) => Args::new(m),
            _ => panic!("an object"),
        }
    }

    #[test]
    fn a_line_is_an_id_a_command_and_arguments() {
        let (id, cmd, mut a, wait) =
            parse(r#"{"id":3,"cmd":"step","ticks":10,"timeout_ms":5}"#).unwrap();
        assert_eq!((id, cmd.as_str()), (json!(3), "step"));
        assert_eq!(wait, Duration::from_millis(5));
        assert_eq!(a.int("ticks", 1..=100), Ok(10));
        assert_eq!(a.finish(), Ok(()));
    }

    #[test]
    fn bad_lines_are_errors_with_the_id_where_there_is_one() {
        for (line, id) in [
            ("{", Value::Null),
            ("[1]", Value::Null),
            (r#"{"id":9}"#, json!(9)),
            (r#"{"id":9,"cmd":4}"#, json!(9)),
            (r#"{"id":9,"cmd":"x","timeout_ms":-1}"#, json!(9)),
        ] {
            assert_eq!(parse(line).unwrap_err().0, id, "{line}");
        }
    }

    #[test]
    fn arguments_are_checked() {
        let mut a = args(json!({"n": 900, "t": [1], "b": "maybe", "h": "0x81", "x": 1}));
        assert!(a.int("n", 0..=100).unwrap_err().contains("900"));
        assert!(a.str("t").is_err());
        assert!(a.opt_bool("b").is_err());
        assert_eq!(a.int("h", 0..=255), Ok(0x81));
        assert!(a.str("missing").unwrap_err().contains("missing"));
        assert!(a.finish().unwrap_err().contains("`x`"));
    }

    /// The server end to end, over its own socket: one client's good and bad
    /// lines, a picture's bytes, and a line over the limit.
    #[test]
    fn no_command_takes_an_argument_the_request_takes() {
        for (cmd, args, _) in COMMANDS {
            for taken in ["id=", "cmd=", "timeout_ms="] {
                assert!(!args.split(' ').any(|a| a.starts_with(taken)), "{cmd}");
            }
        }
    }

    #[test]
    fn only_the_app_root_and_the_debugging_shell_are_served() {
        let own = 10_124;
        for uid in [own, 0, SHELL_UID] {
            assert!(allowed(uid, own, true), "{uid}");
        }
        // Another app, the system, the media user, an unread credential.
        for uid in [10_125, 110_124, 1000, 1013, u32::MAX] {
            assert!(!allowed(uid, own, true), "{uid}");
        }
        assert!(
            !allowed(SHELL_UID, own, false),
            "no such shell on a desktop"
        );
    }

    #[test]
    fn a_stranger_gets_one_refusal_and_no_command_runs() {
        // The kernel names the peer: here, this very process.
        let (mut client, server) = UnixStream::pair().unwrap();
        // SAFETY: as in `may_connect`.
        assert_eq!(peer_uid(&server).unwrap(), unsafe { libc::getuid() });
        let (tx, rx) = sync_channel(1);
        client
            .write_all(b"{\"id\":1,\"cmd\":\"ping\"}\n{\"id\":2,\"cmd\":\"freeze\"}\n")
            .unwrap();
        serve(server, &tx, |_| false).unwrap();
        let mut said = String::new();
        // The unread requests may turn the close into a reset.
        let _ = client.read_to_string(&mut said);
        assert_eq!(said.lines().count(), 1, "{said}");
        assert!(said.contains("not allowed"), "{said}");
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn a_client_is_answered_line_by_line() {
        let name = format!("legaia-test-control-{}", std::process::id());
        start_on(&name).unwrap();
        // The event loop's stand-in.
        std::thread::spawn(|| {
            loop {
                let Some(r) = poll() else {
                    std::thread::sleep(Duration::from_millis(2));
                    continue;
                };
                let a = match r.cmd.as_str() {
                    "shot" => Ok(Answer {
                        data: json!({"w": 2}),
                        image: Some(CaptureImage {
                            rgba: vec![255; 16],
                            width: 2,
                            height: 2,
                        }),
                    }),
                    "state" => Ok(json!({"screen": "title"}).into()),
                    _ => Err("no".into()),
                };
                r.answer(a);
            }
        });
        let connect =
            || UnixStream::connect_addr(&SocketAddr::from_abstract_name(&name).unwrap()).unwrap();
        let s = connect();
        let mut w = s.try_clone().unwrap();
        let mut r = BufReader::new(s);
        let mut ask = |line: &str| -> (Value, Vec<u8>) {
            // The server closes on an overlong line before all of it is sent.
            let sent = w.write_all(format!("{line}\n").as_bytes());
            assert!(sent.is_ok() || line.len() as u64 > MAX_LINE);
            let mut l = String::new();
            r.read_line(&mut l).unwrap();
            let v: Value = serde_json::from_str(&l).unwrap();
            let mut b = vec![0; v["bytes"].as_u64().unwrap_or(0) as usize];
            r.read_exact(&mut b).unwrap();
            (v, b)
        };
        assert_eq!(ask(r#"{"id":1,"cmd":"ping"}"#).0["data"]["server"], MARKER);
        assert_eq!(ask("nonsense").0["ok"], false);
        assert_eq!(ask(r#"{"cmd":"ping","x":1}"#).0["ok"], false);
        assert_eq!(ask(r#"{"cmd":"rm"}"#).0["ok"], false);
        assert_eq!(ask(r#"{"cmd":"state"}"#).0["data"]["screen"], "title");
        assert_eq!(ask(r#"{"id":"a","cmd":"step"}"#).0["error"], "no");
        let (v, png) = ask(r#"{"id":2,"cmd":"shot"}"#);
        assert_eq!(v["id"], 2);
        assert_eq!(&png[1..4], b"PNG");
        note_log(log::Level::Info, "one line");
        let (v, _) = ask(r#"{"cmd":"log","grep":"one line"}"#);
        assert_eq!(v["data"]["lines"][0], "[INFO] one line");
        let (v, _) = ask(&"x".repeat(MAX_LINE as usize + 10));
        assert!(v["error"].as_str().unwrap().contains("too long"));
        // Another client after that one.
        drop((w, r));
        let mut s = connect();
        s.write_all(b"{\"cmd\":\"help\"}\n").unwrap();
        let mut l = String::new();
        BufReader::new(s).read_line(&mut l).unwrap();
        assert!(l.contains("monster_cast"));
    }
}

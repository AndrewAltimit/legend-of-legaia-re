use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use legaia_mes::{Interpreter, SubstituteOpcode, Token, is_empty_section, iter_tokens, line_leads};

#[derive(Parser)]
#[command(
    name = "mes",
    version = legaia_release_version::VERSION,
    about = "Legaia dialog-text (MES encoding) inspector"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Size, line leads, and whether the file is the empty MES section every
    /// scene bundle ships.
    ///
    /// Input: a decompressed scene MAN, where the dialog lives. For readable
    /// dialog text, prefer `legaia-patcher translate export`.
    Info { path: PathBuf },
    /// Greedy bytecode disassembly from a byte offset.
    Disasm {
        path: PathBuf,
        /// Start offset for the bytecode walk.
        #[arg(long, value_parser = parse_hex_usize, default_value = "0")]
        start: usize,
        /// Stop after this many tokens (0 = no limit).
        #[arg(long, default_value_t = 0)]
        limit: usize,
    },
    /// Walk the bytecode interpreter over one line and print its events.
    Events {
        path: PathBuf,
        /// Byte offset of the line's first text byte.
        #[arg(long, value_parser = parse_hex_usize, default_value = "0")]
        start: usize,
        /// Print as one event per line (`Glyph(0x9D)`), else use the
        /// compact `render_summary` form.
        #[arg(long, default_value_t = false)]
        verbose: bool,
    },
    /// Group a conversation branch into **dialog boxes** - the page-at-a-time
    /// view, rather than the segment-at-a-time one the runtime steps through.
    ///
    /// Retail's per-actor dialog SM (`FUN_80039B7C`) shows up to three `0x1F`
    /// lines per window and then reads the control byte that follows the last
    /// one to decide what the pager does next. This walks that grouping from a
    /// starting `0x1F` lead and prints one line per box: its rows and the
    /// dispatch that ends it. Useful when editing a MAN's dialog, where what
    /// matters is which lines share a window.
    Boxes {
        /// A blob containing `0x1F`-lead dialog segments: a decompressed MAN.
        path: PathBuf,
        /// Byte offset of the first `0x1F` lead. Defaults to the first one in
        /// the file.
        #[arg(long, value_parser = parse_hex_usize)]
        start: Option<usize>,
        /// Stop after this many boxes (also the runaway guard).
        #[arg(long, default_value_t = 32)]
        limit: usize,
        /// Walk every `0x1F` lead in the file, not just one branch. A raw
        /// scene entry is full of `0x1F` bytes that are not dialog leads, so
        /// this filters to boxes with a recognised dispatch byte and no empty
        /// row - pass `--unfiltered` to see every hit.
        #[arg(long)]
        all: bool,
        /// With `--all`, print every `0x1F` hit including the coincidental ones.
        #[arg(long)]
        unfiltered: bool,
    },
}

/// Rust ignores SIGPIPE by default; restore SIG_DFL so `mes disasm f | head`
/// exits quietly instead of panicking on a broken pipe.
fn reset_sigpipe() {
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}

fn main() -> Result<()> {
    reset_sigpipe();
    match Cli::parse().cmd {
        Cmd::Info { path } => info(&path),
        Cmd::Disasm { path, start, limit } => disasm(&path, start, limit),
        Cmd::Events {
            path,
            start,
            verbose,
        } => events(&path, start, verbose),
        Cmd::Boxes {
            path,
            start,
            limit,
            all,
            unfiltered,
        } => boxes(&path, start, limit, all, unfiltered),
    }
}

/// Group `0x1F`-lead dialog segments into boxes and print them.
fn boxes(
    path: &PathBuf,
    start: Option<usize>,
    limit: usize,
    all: bool,
    unfiltered: bool,
) -> Result<()> {
    let raw = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    let leads: Vec<usize> = if all {
        line_leads(&raw)
    } else {
        let at = match start {
            Some(s) => s,
            None => raw
                .iter()
                .position(|b| *b == 0x1F)
                .context("no 0x1F dialog lead in this file")?,
        };
        vec![at]
    };

    println!("file:  {}", path.display());
    println!("size:  {} bytes", raw.len());
    println!("rows per box: {}", legaia_mes::dialog_box::LINES_PER_BOX);

    let mut total = 0usize;
    let mut covered = 0usize;
    for lead in leads {
        let packed = legaia_mes::dialog_box::pack_boxes(&raw, lead, limit);
        if packed.is_empty() {
            continue;
        }
        if all && packed[0].lead != lead {
            continue;
        }
        // A raw scene entry carries plenty of `0x1F` bytes that are not dialog
        // leads. A real box has a dispatch byte the pager recognises and no
        // zero-length row; both together cut the coincidences.
        if all
            && !unfiltered
            && (matches!(packed[0].dispatch, legaia_mes::Dispatch::Unknown(_))
                || packed[0].lines.iter().any(|r| r.is_empty()))
        {
            continue;
        }
        for b in &packed {
            let rows: Vec<String> = b
                .lines
                .iter()
                .map(|r| format!("{:#x}..{:#x} ({}B)", r.start, r.end, r.len()))
                .collect();
            println!(
                "  box @{:#08x}  {} row(s) [{}]  dispatch {:?} @{:#x}",
                b.lead,
                b.lines.len(),
                rows.join(", "),
                b.dispatch,
                b.dispatch_at
            );
            covered += b.dispatch_at.saturating_sub(b.lead);
        }
        total += packed.len();
        if !all {
            break;
        }
    }
    println!("-- {total} box(es), {covered} bytes grouped");
    Ok(())
}

fn info(path: &PathBuf) -> Result<()> {
    let raw = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    println!("file:    {}", path.display());
    println!("size:    {} bytes", raw.len());
    println!("empty MES section: {}", is_empty_section(&raw));
    println!("0x1F line leads:   {}", line_leads(&raw).len());
    Ok(())
}

fn disasm(path: &PathBuf, start: usize, limit: usize) -> Result<()> {
    let raw = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    println!(
        "# bytecode disasm of {} (start=0x{start:X})",
        path.display()
    );
    for (count, (off, tok)) in iter_tokens(&raw, start).enumerate() {
        if limit > 0 && count >= limit {
            println!("# ... stopped at limit {limit}");
            break;
        }
        println!("  {:>6X}: {}", off, render_token(tok));
    }
    Ok(())
}

fn render_token(t: Token) -> String {
    match t {
        Token::EndOfMessage(b) => format!("END    0x{:02X}", b),
        Token::Glyph(g) => format!("GLYPH  0x{:02X}", g),
        Token::WideGlyph(op, arg) => format!("WIDE   0x{:02X} 0x{:02X}", op, arg),
        Token::Substitute { kind, arg } => {
            let tag = match kind {
                SubstituteOpcode::CharacterName => "char_name",
                SubstituteOpcode::ItemName => "item_name",
                SubstituteOpcode::MagicName => "magic_name",
                SubstituteOpcode::ItemNameAlt => "item_name(alt)",
                SubstituteOpcode::SpellName => "spell_name",
                SubstituteOpcode::QuestName => "quest_name",
            };
            format!("SUBST  {}  arg=0x{:02X}", tag, arg)
        }
        Token::Spacing(n) => format!("SPACE  0x{:02X}", n),
        Token::SkipTwo(n) => format!("SKIP   0x{:02X}", n),
        Token::Control(b) => format!("CTRL   0x{:02X}  ; page-break / wait", b),
        Token::Truncated(op) => format!("TRUNC  0x{:02X}", op),
    }
}

fn events(path: &PathBuf, start: usize, verbose: bool) -> Result<()> {
    let raw = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    let events = Interpreter::new_at(&raw, start).collect_events();
    println!(
        "# line at 0x{start:X} of {} ({} events)",
        path.display(),
        events.len()
    );
    if verbose {
        for ev in &events {
            println!("  {ev:?}");
        }
    } else {
        println!("{}", Interpreter::render_summary(&events));
    }
    Ok(())
}

fn parse_hex_usize(s: &str) -> std::result::Result<usize, String> {
    let s = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or(s);
    usize::from_str_radix(s, 16).map_err(|e| e.to_string())
}

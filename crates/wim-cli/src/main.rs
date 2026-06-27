//! Interactive CLI test harness for the Water IME engine.
//!
//! Reads input line-by-line from stdin, parses each character as a
//! [`KeyEvent`], feeds it to the engine, and
//! displays the composing status and candidate list after each key.

use std::path::PathBuf;

use wim_core::Result;
use wim_core::engine::Engine;
use wim_core::key::{KeyCode, KeyEvent, Modifiers};

/// Print the help message to stderr.
fn print_help() {
    eprintln!("Water IME CLI");
    eprintln!("Usage:");
    eprintln!("  wim-cli [config-directory]");
    eprintln!();
    eprintln!("Interactive commands:");
    eprintln!("  <letter>    -- Input pinyin");
    eprintln!("  <space>     -- Select candidate / commit");
    eprintln!("  <backspace> -- Delete last character");
    eprintln!("  <enter>     -- Commit composing text");
    eprintln!("  <number>    -- Select candidate (1-9)");
    eprintln!("  .quit       -- Exit");
    eprintln!("  .help       -- Show this help");
    eprintln!("  .ascii      -- Toggle ASCII mode");
}

fn main() -> Result<()> {
    let config_dir = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
            PathBuf::from(home).join(".config/wim")
        });

    let mut engine = Engine::new(&config_dir)?;

    println!("Water IME CLI (config: {})", config_dir.display());
    println!("Type .help for help");

    loop {
        let mut input = String::new();
        if std::io::stdin().read_line(&mut input).is_err() {
            break;
        }
        let input = input.trim();

        match input {
            ".quit" | ".q" => break,
            ".help" => print_help(),
            ".ascii" => {
                let event = KeyEvent {
                    code: KeyCode::F(1),
                    text: None,
                    modifiers: Modifiers::default(),
                    is_release: false,
                };
                engine.process_key(event);
                println!("ASCII mode toggled");
                continue;
            }
            "" => {
                let status = engine.session_status();
                if !status.composing.is_empty() {
                    let event = KeyEvent {
                        code: KeyCode::Enter,
                        text: None,
                        modifiers: Modifiers::default(),
                        is_release: false,
                    };
                    if let wim_core::engine::EngineOutput::Committed { text } =
                        engine.process_key(event)
                    {
                        println!("▶ {}", text);
                    }
                }
            }
            _ => {
                for ch in input.chars() {
                    let event = parse_input_char(ch, input);
                    match engine.process_key(event) {
                        wim_core::engine::EngineOutput::Composing(_) => {}
                        wim_core::engine::EngineOutput::Committed { text } => {
                            println!("▶ {}", text);
                        }
                        wim_core::engine::EngineOutput::Passthrough => {}
                    }
                }
            }
        }

        let status = engine.session_status();
        if !status.composing.is_empty() {
            print!("\rcomposing: {}", status.composing);
            if !status.candidates.is_empty() {
                print!("  [");
                let start = status.page * status.page_size;
                for (i, cand) in status
                    .candidates
                    .iter()
                    .enumerate()
                    .skip(start)
                    .take(status.page_size)
                {
                    if i == status.selected {
                        print!(" ▶{}{}◀", cand.text, cand.comment.as_deref().unwrap_or(""));
                    } else {
                        print!(" {}{}", cand.text, cand.comment.as_deref().unwrap_or(""));
                    }
                }
                print!(" ]");
            }
            println!();
        }
    }

    Ok(())
}

/// Map a single input character to a [`KeyEvent`].
///
/// Handles special characters: `\x7f`/`\x08` → BackSpace, space → Space,
/// `\x1b` → Escape.
fn parse_input_char(ch: char, _raw: &str) -> KeyEvent {
    if ch == '\x7f' || ch == '\x08' {
        return KeyEvent {
            code: KeyCode::BackSpace,
            text: None,
            modifiers: Modifiers::default(),
            is_release: false,
        };
    }
    if ch == ' ' {
        return KeyEvent {
            code: KeyCode::Space,
            text: Some(' '),
            modifiers: Modifiers::default(),
            is_release: false,
        };
    }
    if ch == '\x1b' {
        return KeyEvent {
            code: KeyCode::Escape,
            text: None,
            modifiers: Modifiers::default(),
            is_release: false,
        };
    }
    KeyEvent::from_char(ch)
}

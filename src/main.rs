use std::io::{self, BufRead, Write};

use tbrpg::action::{Line, classify_line};
use tbrpg::llm::{InterpretError, Interpreter, SIDECAR_GGUF};
use tbrpg::world::Position;

fn main() {
    if let Err(err) = run() {
        eprintln!("{err}");
        std::process::exit(1);
    }
}

fn run() -> io::Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    let mut lines = stdin.lock().lines();
    let mut here = Position::origin();

    let mut interpreter = match Interpreter::load() {
        Ok(interpreter) => Some(interpreter),
        Err(err) => {
            writeln!(
                stdout,
                "{err}\nCardinals still work. Sentences will not, until TBRPG_MODEL points at a GGUF or {SIDECAR_GGUF} sits next to the binary."
            )?;
            None
        }
    };

    writeln!(
        stdout,
        "You wake in the Void. Cardinals only. Type quit to leave.\n{}",
        here.describe()
    )?;
    stdout.flush()?;

    loop {
        write!(stdout, "> ")?;
        stdout.flush()?;

        let Some(line) = lines.next() else {
            writeln!(stdout)?;
            break;
        };
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }

        match classify_line(&line) {
            Line::Quit => {
                writeln!(stdout, "The Void forgets you.")?;
                break;
            }
            Line::Move(direction) => {
                here.apply(direction);
                writeln!(stdout, "{}", here.describe())?;
            }
            Line::Reject => {
                writeln!(stdout, "the Void does not understand")?;
            }
            Line::NeedsModel => match interpreter.as_mut() {
                None => {
                    writeln!(
                        stdout,
                        "{}",
                        InterpretError::Unreachable("no GGUF loaded".into())
                    )?;
                }
                Some(interpreter) => match interpreter.interpret(&line) {
                    Ok(direction) => {
                        here.apply(direction);
                        writeln!(stdout, "{}", here.describe())?;
                    }
                    Err(InterpretError::Unusable) => {
                        writeln!(stdout, "the Void does not understand")?;
                    }
                    Err(err) => {
                        writeln!(stdout, "{err}")?;
                    }
                },
            },
        }
    }

    Ok(())
}

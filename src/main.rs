use std::io::{self, BufRead, Write};

use tbrpg::action::{Command, Line, classify_line};
use tbrpg::item::{FixtureKind, ItemKind};
use tbrpg::llm::{InterpretError, Interpreter, SIDECAR_GGUF};
use tbrpg::player::Player;
use tbrpg::world::{OpenOutcome, World};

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
    let mut player = Player::new();
    let mut world = World::new();

    let mut interpreter = match Interpreter::load() {
        Ok(interpreter) => Some(interpreter),
        Err(err) => {
            writeln!(
                stdout,
                "{err}\nCardinals, take, open, and inventory still work. Sentences will not, until TBRPG_MODEL points at a GGUF or {SIDECAR_GGUF} sits next to the binary."
            )?;
            None
        }
    };

    writeln!(
        stdout,
        "You wake in the Void with an empty bag. Cardinals, take, open, inventory. Type quit to leave.\n{}",
        world.describe(player.position)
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
                apply_command(
                    &mut player,
                    &mut world,
                    Command::Move(direction),
                    &mut stdout,
                )?;
            }
            Line::Take => {
                writeln!(stdout, "{}", take_here(&mut player, &mut world))?;
            }
            Line::Open => {
                writeln!(stdout, "{}", open_here(&mut player, &mut world))?;
            }
            Line::Inventory => {
                writeln!(stdout, "{}", player.inventory_text())?;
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
                    Ok(command) => {
                        apply_command(&mut player, &mut world, command, &mut stdout)?;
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

fn apply_command(
    player: &mut Player,
    world: &mut World,
    command: Command,
    stdout: &mut impl Write,
) -> io::Result<()> {
    match command {
        Command::Move(direction) => {
            player.position.apply(direction);
            writeln!(stdout, "{}", world.describe(player.position))?;
        }
        Command::Take(kind) => {
            writeln!(stdout, "{}", take_item(player, world, kind))?;
        }
        Command::Open(fixture) => {
            writeln!(stdout, "{}", open_fixture(player, world, fixture))?;
        }
        Command::Inventory => {
            writeln!(stdout, "{}", player.inventory_text())?;
        }
    }
    Ok(())
}

fn take_here(player: &mut Player, world: &mut World) -> String {
    match world.take_here(player.position) {
        Some(item) => {
            player.add(item);
            format!("You take the {}.", item.as_str())
        }
        None => "There is nothing to take.".to_string(),
    }
}

fn take_item(player: &mut Player, world: &mut World, kind: ItemKind) -> String {
    if world.take_at(player.position, kind) {
        player.add(kind);
        format!("You take the {}.", kind.as_str())
    } else {
        "There is nothing to take.".to_string()
    }
}

fn open_here(player: &mut Player, world: &mut World) -> String {
    open_message(world.open_here(player.position, |kind| player.has(kind)))
}

fn open_fixture(player: &mut Player, world: &mut World, fixture: FixtureKind) -> String {
    open_message(world.open_at(player.position, fixture, |kind| player.has(kind)))
}

fn open_message(outcome: OpenOutcome) -> String {
    match outcome {
        OpenOutcome::NothingToOpen => "There is nothing to open.".to_string(),
        OpenOutcome::Unlocked => "You unlock the chest. It is empty.".to_string(),
        OpenOutcome::AlreadyOpen => "The chest is already open.".to_string(),
        OpenOutcome::NoFittingKey => "You have no key that fits.".to_string(),
    }
}

//! Cardinals in the Void: +x is east, +y is north.

use serde::{Deserialize, Serialize};
use strum::EnumIter;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, EnumIter)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    North,
    South,
    East,
    West,
}

impl Direction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::North => "north",
            Self::South => "south",
            Self::East => "east",
            Self::West => "west",
        }
    }
}

pub enum Line {
    Quit,
    Move(Direction),
    NeedsModel,
    /// CSI/arrow junk, fillers, or no letters — do not call the model.
    Reject,
}

/// Exact tokens only (trim + ASCII casefold). Sentences go to the model.
pub fn classify_line(raw: &str) -> Line {
    let line = raw.trim();
    if line.eq_ignore_ascii_case("quit") || line.eq_ignore_ascii_case("q") {
        return Line::Quit;
    }
    if let Some(direction) = parse_bypass(line) {
        return Line::Move(direction);
    }
    if is_noise(line) {
        return Line::Reject;
    }
    Line::NeedsModel
}

/// ESC/CSI (including caret notation like `^[[A`), filler tokens, or no letters.
pub fn is_noise(line: &str) -> bool {
    let line = line.trim();
    if line.contains('\u{1b}') || line.contains("^[") {
        return true;
    }
    if !line.chars().any(|c| c.is_alphabetic()) {
        return true;
    }
    matches!(
        line.to_ascii_lowercase().as_str(),
        "hmm" | "hm" | "hmmm" | "oops" | "ok" | "okay" | "uh" | "um" | "ah" | "huh" | "mhm"
    )
}

pub fn parse_bypass(line: &str) -> Option<Direction> {
    match line.trim().to_ascii_lowercase().as_str() {
        "n" | "north" => Some(Direction::North),
        "s" | "south" => Some(Direction::South),
        "e" | "east" => Some(Direction::East),
        "w" | "west" => Some(Direction::West),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bypass_short_and_long_and_case() {
        assert_eq!(parse_bypass("n"), Some(Direction::North));
        assert_eq!(parse_bypass("north"), Some(Direction::North));
        assert_eq!(parse_bypass("NORTH"), Some(Direction::North));
        assert_eq!(parse_bypass("  East  "), Some(Direction::East));
        assert_eq!(parse_bypass("s"), Some(Direction::South));
        assert_eq!(parse_bypass("w"), Some(Direction::West));
    }

    #[test]
    fn quit_is_not_a_move() {
        assert!(matches!(classify_line("quit"), Line::Quit));
        assert!(matches!(classify_line("Q"), Line::Quit));
        assert_eq!(parse_bypass("quit"), None);
    }

    #[test]
    fn sentences_are_not_bypass() {
        assert_eq!(parse_bypass("I wander north"), None);
        assert!(matches!(classify_line("I wander north"), Line::NeedsModel));
    }

    #[test]
    fn fillers_and_ellipsis_are_rejected() {
        assert!(matches!(classify_line("hmm"), Line::Reject));
        assert!(matches!(classify_line("OOPS"), Line::Reject));
        assert!(matches!(classify_line("ok"), Line::Reject));
        assert!(matches!(classify_line("..."), Line::Reject));
        assert!(matches!(classify_line("***"), Line::Reject));
    }

    #[test]
    fn csi_arrows_are_rejected() {
        assert!(matches!(classify_line(" ^[[A"), Line::Reject));
        assert!(matches!(classify_line("\u{1b}[A"), Line::Reject));
    }

    #[test]
    fn real_sentences_are_not_noise() {
        assert!(!is_noise("I wander toward the pale north"));
        assert!(matches!(
            classify_line("I wander toward the pale north"),
            Line::NeedsModel
        ));
    }
}

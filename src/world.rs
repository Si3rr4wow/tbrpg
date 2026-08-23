use crate::action::Direction;

/// A point in the Void. No walls, no clamps: every cardinal always applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

impl Position {
    pub const ORIGIN: Self = Self { x: 0, y: 0 };

    pub fn origin() -> Self {
        Self::ORIGIN
    }

    pub fn apply(&mut self, direction: Direction) {
        match direction {
            Direction::North => self.y += 1,
            Direction::South => self.y -= 1,
            Direction::East => self.x += 1,
            Direction::West => self.x -= 1,
        }
    }

    pub fn describe(self) -> String {
        format!(
            "The Void stretches in every direction. You are at ({}, {}).",
            self.x, self.y
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_cardinal_from_origin() {
        let mut p = Position::origin();
        p.apply(Direction::North);
        assert_eq!(p, Position { x: 0, y: 1 });

        let mut p = Position::origin();
        p.apply(Direction::South);
        assert_eq!(p, Position { x: 0, y: -1 });

        let mut p = Position::origin();
        p.apply(Direction::East);
        assert_eq!(p, Position { x: 1, y: 0 });

        let mut p = Position::origin();
        p.apply(Direction::West);
        assert_eq!(p, Position { x: -1, y: 0 });
    }

    #[test]
    fn path_is_additive() {
        let mut p = Position::origin();
        p.apply(Direction::North);
        p.apply(Direction::North);
        p.apply(Direction::East);
        assert_eq!(p, Position { x: 1, y: 2 });
    }

    #[test]
    fn far_from_origin_is_not_clamped() {
        let mut p = Position::origin();
        for _ in 0..100 {
            p.apply(Direction::West);
        }
        assert_eq!(p, Position { x: -100, y: 0 });
    }
}

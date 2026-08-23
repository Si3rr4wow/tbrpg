use std::collections::HashMap;

use crate::action::Direction;
use crate::item::ItemKind;

/// A point in the Void. No walls, no clamps: every cardinal always applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

impl Position {
    pub const ORIGIN: Self = Self { x: 0, y: 0 };
    pub const KEY_START: Self = Self { x: 0, y: 2 };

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

pub struct World {
    ground: HashMap<Position, ItemKind>,
}

impl World {
    pub fn new() -> Self {
        let mut ground = HashMap::new();
        ground.insert(Position::KEY_START, ItemKind::Key);
        Self { ground }
    }

    pub fn item_at(&self, pos: Position) -> Option<ItemKind> {
        self.ground.get(&pos).copied()
    }

    /// Same cell only. Removes `kind` from the ground if it is there.
    pub fn take_at(&mut self, pos: Position, kind: ItemKind) -> bool {
        if self.ground.get(&pos) == Some(&kind) {
            self.ground.remove(&pos);
            true
        } else {
            false
        }
    }

    /// Take whatever is on this tile, if anything.
    pub fn take_here(&mut self, pos: Position) -> Option<ItemKind> {
        self.ground.remove(&pos)
    }

    pub fn describe(&self, pos: Position) -> String {
        let mut text = pos.describe();
        if let Some(item) = self.item_at(pos) {
            text.push('\n');
            text.push_str(&format!("A {} lies here.", item.as_str()));
        }
        text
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

    #[test]
    fn key_starts_at_zero_two() {
        let world = World::new();
        assert_eq!(world.item_at(Position::KEY_START), Some(ItemKind::Key));
        assert_eq!(world.item_at(Position::origin()), None);
    }

    #[test]
    fn take_from_origin_fails() {
        let mut world = World::new();
        assert!(!world.take_at(Position::origin(), ItemKind::Key));
        assert_eq!(world.item_at(Position::KEY_START), Some(ItemKind::Key));
    }

    #[test]
    fn take_at_key_succeeds_once() {
        let mut world = World::new();
        assert!(world.take_at(Position::KEY_START, ItemKind::Key));
        assert_eq!(world.item_at(Position::KEY_START), None);
        assert!(!world.take_at(Position::KEY_START, ItemKind::Key));
    }

    #[test]
    fn describe_mentions_key_only_while_on_ground() {
        let mut world = World::new();
        let at_key = world.describe(Position::KEY_START);
        assert!(at_key.contains("A key lies here."));
        assert!(!world.describe(Position::origin()).contains("lies here"));

        world.take_at(Position::KEY_START, ItemKind::Key);
        assert!(!world.describe(Position::KEY_START).contains("lies here"));
    }
}

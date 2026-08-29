use std::collections::HashMap;

use crate::action::Direction;
use crate::item::{FixtureKind, ItemKind};

/// A point in the Void. No walls, no clamps: every cardinal always applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

impl Position {
    pub const ORIGIN: Self = Self { x: 0, y: 0 };
    pub const KEY_START: Self = Self { x: 0, y: 2 };
    pub const CHEST_START: Self = Self { x: -1, y: 1 };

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Thing {
    Item(ItemKind),
    Chest { locked: bool, opens_with: ItemKind },
}

impl Thing {
    fn look_line(&self) -> String {
        match self {
            Self::Item(kind) => format!("A {} lies here.", kind.as_str()),
            Self::Chest { locked: true, .. } => "A locked chest sits here.".to_string(),
            Self::Chest { locked: false, .. } => {
                "An open chest sits here. It is empty.".to_string()
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
struct Tile {
    things: Vec<Thing>,
}

impl Tile {
    fn is_empty(&self) -> bool {
        self.things.is_empty()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum OpenOutcome {
    NothingToOpen,
    Unlocked,
    AlreadyOpen,
    NoFittingKey,
}

pub struct World {
    tiles: HashMap<Position, Tile>,
}

impl World {
    pub fn new() -> Self {
        let mut tiles = HashMap::new();
        tiles.insert(
            Position::KEY_START,
            Tile {
                things: vec![Thing::Item(ItemKind::ChestKey)],
            },
        );
        tiles.insert(
            Position::CHEST_START,
            Tile {
                things: vec![Thing::Chest {
                    locked: true,
                    opens_with: ItemKind::ChestKey,
                }],
            },
        );
        Self { tiles }
    }

    pub fn item_at(&self, pos: Position) -> Option<ItemKind> {
        self.tiles.get(&pos).and_then(|tile| {
            tile.things.iter().find_map(|thing| match thing {
                Thing::Item(kind) => Some(*kind),
                Thing::Chest { .. } => None,
            })
        })
    }

    pub fn has_fixture(&self, pos: Position, fixture: FixtureKind) -> bool {
        self.tiles.get(&pos).is_some_and(|tile| {
            tile.things.iter().any(|thing| match (thing, fixture) {
                (Thing::Chest { .. }, FixtureKind::Chest) => true,
                _ => false,
            })
        })
    }

    /// Same cell only. Removes a matching portable item if it is there.
    pub fn take_at(&mut self, pos: Position, kind: ItemKind) -> bool {
        let Some(tile) = self.tiles.get_mut(&pos) else {
            return false;
        };
        let Some(index) = tile.things.iter().position(|thing| match thing {
            Thing::Item(here) => *here == kind,
            Thing::Chest { .. } => false,
        }) else {
            return false;
        };
        tile.things.remove(index);
        if tile.is_empty() {
            self.tiles.remove(&pos);
        }
        true
    }

    /// Take the first portable thing on this tile, if any.
    pub fn take_here(&mut self, pos: Position) -> Option<ItemKind> {
        let tile = self.tiles.get_mut(&pos)?;
        let index = tile.things.iter().position(|thing| matches!(thing, Thing::Item(_)))?;
        let Thing::Item(kind) = tile.things.remove(index) else {
            unreachable!("position was an item");
        };
        if tile.is_empty() {
            self.tiles.remove(&pos);
        }
        Some(kind)
    }

    pub fn open_here(&mut self, pos: Position, has_item: impl Fn(ItemKind) -> bool) -> OpenOutcome {
        self.open_chest_at(pos, has_item)
    }

    pub fn open_at(
        &mut self,
        pos: Position,
        fixture: FixtureKind,
        has_item: impl Fn(ItemKind) -> bool,
    ) -> OpenOutcome {
        match fixture {
            FixtureKind::Chest => self.open_chest_at(pos, has_item),
        }
    }

    fn open_chest_at(
        &mut self,
        pos: Position,
        has_item: impl Fn(ItemKind) -> bool,
    ) -> OpenOutcome {
        let Some(tile) = self.tiles.get_mut(&pos) else {
            return OpenOutcome::NothingToOpen;
        };
        let Some(thing) = tile.things.iter_mut().find(|thing| matches!(thing, Thing::Chest { .. }))
        else {
            return OpenOutcome::NothingToOpen;
        };
        let Thing::Chest { locked, opens_with } = thing else {
            unreachable!("find matched a chest");
        };
        if !*locked {
            return OpenOutcome::AlreadyOpen;
        }
        if !has_item(*opens_with) {
            return OpenOutcome::NoFittingKey;
        }
        *locked = false;
        OpenOutcome::Unlocked
    }

    pub fn describe(&self, pos: Position) -> String {
        let mut text = pos.describe();
        if let Some(tile) = self.tiles.get(&pos) {
            for thing in &tile.things {
                text.push('\n');
                text.push_str(&thing.look_line());
            }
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
    fn chest_key_starts_at_zero_two() {
        let world = World::new();
        assert_eq!(world.item_at(Position::KEY_START), Some(ItemKind::ChestKey));
        assert_eq!(world.item_at(Position::origin()), None);
    }

    #[test]
    fn locked_chest_starts_at_minus_one_one() {
        let world = World::new();
        assert!(world.has_fixture(Position::CHEST_START, FixtureKind::Chest));
        let text = world.describe(Position::CHEST_START);
        assert!(text.contains("A locked chest sits here."));
        assert!(!text.contains("lies here"));
    }

    #[test]
    fn take_from_origin_fails() {
        let mut world = World::new();
        assert!(!world.take_at(Position::origin(), ItemKind::ChestKey));
        assert_eq!(world.item_at(Position::KEY_START), Some(ItemKind::ChestKey));
    }

    #[test]
    fn cannot_take_the_chest() {
        let mut world = World::new();
        assert!(world.take_here(Position::CHEST_START).is_none());
        assert!(world.has_fixture(Position::CHEST_START, FixtureKind::Chest));
    }

    #[test]
    fn take_at_key_succeeds_once() {
        let mut world = World::new();
        assert!(world.take_at(Position::KEY_START, ItemKind::ChestKey));
        assert_eq!(world.item_at(Position::KEY_START), None);
        assert!(!world.take_at(Position::KEY_START, ItemKind::ChestKey));
    }

    #[test]
    fn describe_mentions_key_only_while_on_ground() {
        let mut world = World::new();
        let at_key = world.describe(Position::KEY_START);
        assert!(at_key.contains("A chest key lies here."));
        assert!(!world.describe(Position::origin()).contains("lies here"));

        world.take_at(Position::KEY_START, ItemKind::ChestKey);
        assert!(!world.describe(Position::KEY_START).contains("lies here"));
    }

    #[test]
    fn open_without_key_fails() {
        let mut world = World::new();
        assert_eq!(
            world.open_here(Position::CHEST_START, |_| false),
            OpenOutcome::NoFittingKey
        );
        assert!(world.describe(Position::CHEST_START).contains("locked"));
    }

    #[test]
    fn open_with_chest_key_unlocks_once() {
        let mut world = World::new();
        assert_eq!(
            world.open_at(
                Position::CHEST_START,
                FixtureKind::Chest,
                |kind| kind == ItemKind::ChestKey
            ),
            OpenOutcome::Unlocked
        );
        assert!(world
            .describe(Position::CHEST_START)
            .contains("An open chest sits here. It is empty."));
        assert_eq!(
            world.open_here(Position::CHEST_START, |_| true),
            OpenOutcome::AlreadyOpen
        );
    }

    #[test]
    fn open_away_from_chest_does_nothing() {
        let mut world = World::new();
        assert_eq!(
            world.open_here(Position::origin(), |_| true),
            OpenOutcome::NothingToOpen
        );
    }
}

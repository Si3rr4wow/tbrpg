use crate::item::ItemKind;
use crate::world::Position;

pub struct Player {
    pub position: Position,
    inventory: Vec<ItemKind>,
}

impl Player {
    pub fn new() -> Self {
        Self {
            position: Position::origin(),
            inventory: Vec::new(),
        }
    }

    pub fn add(&mut self, item: ItemKind) {
        self.inventory.push(item);
    }

    pub fn has(&self, kind: ItemKind) -> bool {
        self.inventory.contains(&kind)
    }

    pub fn list_lines(&self) -> Vec<String> {
        self.inventory
            .iter()
            .map(|item| format!("- {}", item.as_str()))
            .collect()
    }

    pub fn inventory_text(&self) -> String {
        if self.inventory.is_empty() {
            "You are carrying nothing.".to_string()
        } else {
            format!("You are carrying:\n{}", self.list_lines().join("\n"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_bag_is_a_plain_line() {
        let player = Player::new();
        assert!(player.list_lines().is_empty());
        assert_eq!(player.inventory_text(), "You are carrying nothing.");
    }

    #[test]
    fn add_key_lists_it() {
        let mut player = Player::new();
        player.add(ItemKind::ChestKey);
        assert!(player.has(ItemKind::ChestKey));
        assert_eq!(player.list_lines(), vec!["- chest key".to_string()]);
        assert_eq!(
            player.inventory_text(),
            "You are carrying:\n- chest key"
        );
    }
}

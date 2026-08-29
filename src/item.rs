use serde::{Deserialize, Serialize};
use strum::EnumIter;

/// Things that exist in the Void and may be picked up. The model may only name these.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize, EnumIter)]
pub enum ItemKind {
    #[serde(rename = "chest key")]
    ChestKey,
}

impl ItemKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ChestKey => "chest key",
        }
    }
}

/// Fixed furniture the model may name. Not portable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize, EnumIter)]
#[serde(rename_all = "lowercase")]
pub enum FixtureKind {
    Chest,
}

impl FixtureKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Chest => "chest",
        }
    }
}

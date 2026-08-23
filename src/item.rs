use serde::{Deserialize, Serialize};
use strum::EnumIter;

/// Things that exist in the Void and may be picked up. The model may only name these.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize, EnumIter)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Key,
}

impl ItemKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Key => "key",
        }
    }
}

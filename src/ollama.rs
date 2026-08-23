use std::time::Duration;

use serde::Deserialize;
use serde_json::json;

use crate::action::Direction;

const DEFAULT_HOST: &str = "http://127.0.0.1:11434";
const DEFAULT_MODEL: &str = "llama3.2:3b";

const SYSTEM_PROMPT: &str = "\
You classify a player's sentence in an empty void.
If they clearly ask to go a cardinal direction, set intent to move and direction to north, south, east, or west.
If the text is filler, a typo, hesitation, key-noise, or does not ask to move, set intent to none.
Never invent a direction. Reply with JSON only.";

#[derive(Debug)]
pub enum InterpretError {
    Unreachable(String),
    Unusable,
}

impl std::fmt::Display for InterpretError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreachable(detail) => {
                write!(f, "the whispering daemon is missing ({detail})")
            }
            Self::Unusable => write!(f, "the Void does not understand"),
        }
    }
}

impl std::error::Error for InterpretError {}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Intent {
    Move,
    None,
}

#[derive(Deserialize)]
struct ModelReply {
    intent: Intent,
    #[serde(default)]
    direction: Option<Direction>,
}

#[derive(Deserialize)]
struct ChatResponse {
    message: ChatMessage,
}

#[derive(Deserialize)]
struct ChatMessage {
    content: String,
}

pub fn direction_from_model_json(body: &str) -> Result<Direction, InterpretError> {
    let parsed: ModelReply =
        serde_json::from_str(body.trim()).map_err(|_| InterpretError::Unusable)?;
    match parsed.intent {
        Intent::None => Err(InterpretError::Unusable),
        Intent::Move => parsed.direction.ok_or(InterpretError::Unusable),
    }
}

pub fn interpret(input: &str) -> Result<Direction, InterpretError> {
    let host = std::env::var("OLLAMA_HOST").unwrap_or_else(|_| DEFAULT_HOST.to_string());
    let host = host.trim_end_matches('/');
    let model = std::env::var("OLLAMA_MODEL").unwrap_or_else(|_| DEFAULT_MODEL.to_string());
    let url = format!("{host}/api/chat");

    let payload = json!({
        "model": model,
        "stream": false,
        "format": {
            "type": "object",
            "properties": {
                "intent": {
                    "type": "string",
                    "enum": ["move", "none"]
                },
                "direction": {
                    "type": "string",
                    "enum": ["north", "south", "east", "west"]
                }
            },
            "required": ["intent"]
        },
        "messages": [
            { "role": "system", "content": SYSTEM_PROMPT },
            { "role": "user", "content": input }
        ]
    });

    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(120))
        .build();

    let response: ChatResponse = agent
        .post(&url)
        .send_json(payload)
        .map_err(|err| InterpretError::Unreachable(err.to_string()))?
        .into_json()
        .map_err(|_| InterpretError::Unusable)?;

    direction_from_model_json(&response.message.content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn south_json_ok() {
        assert_eq!(
            direction_from_model_json(r#"{ "intent": "move", "direction": "south" }"#).unwrap(),
            Direction::South
        );
    }

    #[test]
    fn none_intent_is_unusable() {
        assert!(direction_from_model_json(r#"{ "intent": "none" }"#).is_err());
        assert!(
            direction_from_model_json(r#"{ "intent": "none", "direction": "north" }"#).is_err()
        );
    }

    #[test]
    fn move_without_direction_is_unusable() {
        assert!(direction_from_model_json(r#"{ "intent": "move" }"#).is_err());
    }

    #[test]
    fn prose_is_unusable() {
        assert!(direction_from_model_json("you walk south into mist").is_err());
    }

    #[test]
    fn missing_field_is_unusable() {
        assert!(direction_from_model_json(r#"{}"#).is_err());
        assert!(direction_from_model_json(r#"{ "foo": "south" }"#).is_err());
        assert!(direction_from_model_json(r#"{ "direction": "south" }"#).is_err());
    }

    #[test]
    fn northwest_is_unusable() {
        assert!(
            direction_from_model_json(r#"{ "intent": "move", "direction": "northwest" }"#).is_err()
        );
    }
}

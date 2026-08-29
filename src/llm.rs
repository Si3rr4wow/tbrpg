use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use encoding_rs::UTF_8;
use llama_cpp_2::LogOptions;
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::{AddBos, LlamaChatMessage, LlamaChatTemplate, LlamaModel};
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::send_logs_to_tracing;
use serde::{Deserialize, Serialize};
use strum::{EnumIter, IntoEnumIterator};

use crate::action::{Command, Direction};
use crate::item::{FixtureKind, ItemKind};

fn system_prompt() -> String {
    let dirs = join_english(Direction::iter().map(Direction::as_str));
    let items = join_english(ItemKind::iter().map(ItemKind::as_str));
    let fixtures = join_english(FixtureKind::iter().map(FixtureKind::as_str));
    format!(
        "\
You classify a player's sentence in an empty void.
If they clearly ask to go a cardinal direction, set intent to move and direction to {dirs}.
If they ask to look in a bag, backpack, or pockets, or to scan or check inventory, set intent to inventory.
If they ask to pick up, take, grab, or get a thing, set intent to take and item to one of: {items}.
If they ask to open, unlock, or use a key on a thing, set intent to open and fixture to one of: {fixtures}.
Allowed items: {items}. Allowed fixtures: {fixtures}. Never invent an item, fixture, or direction.
If the text is filler, a typo, hesitation, key-noise, or does not match those intents, set intent to none.
Reply with JSON only."
    )
}

fn join_english(names: impl IntoIterator<Item = &'static str>) -> String {
    let names: Vec<_> = names.into_iter().collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => (*one).to_string(),
        [rest @ .., last] => format!("{}, or {last}", rest.join(", ")),
    }
}

/// GBNF twin of the model JSON. One object shape per intent. Do not call
/// `accept()` after `sample()` (which already accepts) — that emptied the
/// grammar stacks and aborted.
fn reply_gbnf() -> String {
    let intents: Vec<_> = Intent::iter().collect();
    let root = intents
        .iter()
        .map(|intent| format!("{}-obj", intent.as_str()))
        .collect::<Vec<_>>()
        .join(" | ");
    let objects = intents
        .iter()
        .copied()
        .map(gbnf_object_rule)
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        r#"root ::= {root}
{objects}
direction ::= {direction}
item ::= {item}
fixture ::= {fixture}
ws ::= [ \t\n]*
"#,
        direction = gbnf_json_string_alts(Direction::iter().map(Direction::as_str)),
        item = gbnf_json_string_alts(ItemKind::iter().map(ItemKind::as_str)),
        fixture = gbnf_json_string_alts(FixtureKind::iter().map(FixtureKind::as_str)),
    )
}

fn gbnf_object_rule(intent: Intent) -> String {
    let mut rule = format!("{}-obj ::= ", intent.as_str());
    rule.push_str(r#""{" ws "\"intent\"" ws ":" ws "#);
    rule.push_str(&gbnf_json_string(intent.as_str()));
    if let Some((key, gbnf_rule)) = intent.extra() {
        rule.push_str(r#" ws "," ws "#);
        rule.push_str(&gbnf_json_string(key));
        rule.push_str(r#" ws ":" ws "#);
        rule.push_str(gbnf_rule);
    }
    rule.push_str(r#" ws "}""#);
    rule
}

fn gbnf_json_string(name: &str) -> String {
    format!(r#""\"{name}\"""#)
}

fn gbnf_json_string_alts(names: impl IntoIterator<Item = &'static str>) -> String {
    names
        .into_iter()
        .map(gbnf_json_string)
        .collect::<Vec<_>>()
        .join(" | ")
}

pub const SIDECAR_GGUF: &str = "qwen2.5-0.5b.gguf";

const CTX_SIZE: u32 = 1024;
const MAX_GEN: i32 = 64;

#[derive(Debug)]
pub enum InterpretError {
    Unreachable(String),
    Unusable,
}

impl std::fmt::Display for InterpretError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreachable(detail) => {
                write!(f, "the whispering weights are missing ({detail})")
            }
            Self::Unusable => write!(f, "the Void does not understand"),
        }
    }
}

impl std::error::Error for InterpretError {}

#[derive(Clone, Copy, Deserialize, Serialize, EnumIter)]
#[serde(rename_all = "lowercase")]
enum Intent {
    Move,
    Take,
    Open,
    Inventory,
    None,
}

impl Intent {
    fn as_str(self) -> &'static str {
        match self {
            Self::Move => "move",
            Self::Take => "take",
            Self::Open => "open",
            Self::Inventory => "inventory",
            Self::None => "none",
        }
    }

    /// Extra JSON field after `intent`: (key, GBNF rule name).
    fn extra(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Move => Some(("direction", "direction")),
            Self::Take => Some(("item", "item")),
            Self::Open => Some(("fixture", "fixture")),
            Self::Inventory | Self::None => None,
        }
    }
}

#[derive(Deserialize)]
struct ModelReply {
    intent: Intent,
    #[serde(default)]
    direction: Option<Direction>,
    #[serde(default)]
    item: Option<ItemKind>,
    #[serde(default)]
    fixture: Option<FixtureKind>,
}

pub fn command_from_model_json(body: &str) -> Result<Command, InterpretError> {
    let parsed: ModelReply =
        serde_json::from_str(body.trim()).map_err(|_| InterpretError::Unusable)?;
    match parsed.intent {
        Intent::None => Err(InterpretError::Unusable),
        Intent::Move => parsed
            .direction
            .map(Command::Move)
            .ok_or(InterpretError::Unusable),
        Intent::Take => parsed
            .item
            .map(Command::Take)
            .ok_or(InterpretError::Unusable),
        Intent::Open => parsed
            .fixture
            .map(Command::Open)
            .ok_or(InterpretError::Unusable),
        Intent::Inventory => Ok(Command::Inventory),
    }
}

/// In-process llama.cpp session. Weights load once; a fresh context is used per prompt
/// so we do not have to store a self-referential `LlamaContext`.
pub struct Interpreter {
    backend: LlamaBackend,
    model: LlamaModel,
}

pub fn resolve_model_path(env_path: Option<&str>, exe_dir: &Path) -> Option<PathBuf> {
    if let Some(raw) = env_path {
        let path = PathBuf::from(raw);
        if path.is_file() {
            return Some(path);
        }
    }
    let sidecar = exe_dir.join(SIDECAR_GGUF);
    sidecar.is_file().then_some(sidecar)
}

impl Interpreter {
    pub fn load() -> Result<Self, InterpretError> {
        let env = std::env::var("TBRPG_MODEL").ok();
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));
        let path = resolve_model_path(env.as_deref(), &exe_dir).ok_or_else(|| {
            InterpretError::Unreachable(format!(
                "set TBRPG_MODEL or put {SIDECAR_GGUF} next to the binary"
            ))
        })?;
        Self::load_from_path(path)
    }

    pub fn load_from_path(path: impl AsRef<Path>) -> Result<Self, InterpretError> {
        let path = path.as_ref();
        if !path.is_file() {
            return Err(InterpretError::Unreachable(format!(
                "{} is not a GGUF file",
                path.display()
            )));
        }

        send_logs_to_tracing(LogOptions::default().with_logs_enabled(false));

        let backend =
            LlamaBackend::init().map_err(|err| InterpretError::Unreachable(err.to_string()))?;

        let model_params = {
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            {
                LlamaModelParams::default().with_n_gpu_layers(1000)
            }
            #[cfg(not(any(target_os = "macos", target_os = "windows")))]
            {
                LlamaModelParams::default()
            }
        };
        let model = LlamaModel::load_from_file(&backend, path, &model_params)
            .map_err(|err| InterpretError::Unreachable(err.to_string()))?;

        Ok(Self { backend, model })
    }

    pub fn interpret(&mut self, input: &str) -> Result<Command, InterpretError> {
        let body = self.generate_json(input)?;
        command_from_model_json(&body)
    }

    fn generate_json(&mut self, input: &str) -> Result<String, InterpretError> {
        let tmpl = match self.model.chat_template(None) {
            Ok(tmpl) => tmpl,
            Err(_) => LlamaChatTemplate::new("llama3")
                .map_err(|err| InterpretError::Unreachable(err.to_string()))?,
        };

        let messages = [
            LlamaChatMessage::new("system".into(), system_prompt())
                .map_err(|err| InterpretError::Unreachable(err.to_string()))?,
            LlamaChatMessage::new("user".into(), input.into())
                .map_err(|err| InterpretError::Unreachable(err.to_string()))?,
        ];
        let prompt = self
            .model
            .apply_chat_template(&tmpl, &messages, true)
            .map_err(|err| InterpretError::Unreachable(err.to_string()))?;

        let tokens = self
            .model
            .str_to_token(&prompt, AddBos::Never)
            .map_err(|err| InterpretError::Unreachable(err.to_string()))?;
        if tokens.is_empty() {
            return Err(InterpretError::Unusable);
        }

        let n_ctx = NonZeroU32::new(CTX_SIZE).expect("CTX_SIZE > 0");
        let ctx_params = LlamaContextParams::default().with_n_ctx(Some(n_ctx));
        let mut ctx = self
            .model
            .new_context(&self.backend, ctx_params)
            .map_err(|err| InterpretError::Unreachable(err.to_string()))?;

        if tokens.len() as u32 >= CTX_SIZE {
            return Err(InterpretError::Unreachable(
                "prompt does not fit in context".into(),
            ));
        }

        let mut batch = LlamaBatch::new(512, 1);
        let last_index = (tokens.len() - 1) as i32;
        for (i, token) in (0_i32..).zip(tokens.into_iter()) {
            batch
                .add(token, i, &[0], i == last_index)
                .map_err(|err| InterpretError::Unreachable(err.to_string()))?;
        }
        ctx.decode(&mut batch)
            .map_err(|err| InterpretError::Unreachable(err.to_string()))?;

        let grammar = LlamaSampler::grammar(&self.model, &reply_gbnf(), "root")
            .map_err(|err| InterpretError::Unreachable(err.to_string()))?;
        let mut sampler = LlamaSampler::chain_simple([grammar, LlamaSampler::greedy()]);

        let mut decoder = UTF_8.new_decoder();
        let mut n_cur = batch.n_tokens();
        let mut out = String::new();
        for _ in 0..MAX_GEN {
            let token = sampler.sample(&ctx, batch.n_tokens() - 1);
            if self.model.is_eog_token(token) {
                break;
            }
            let piece = self
                .model
                .token_to_piece(token, &mut decoder, true, None)
                .map_err(|err| InterpretError::Unreachable(err.to_string()))?;
            out.push_str(&piece);

            batch.clear();
            batch
                .add(token, n_cur, &[0], true)
                .map_err(|err| InterpretError::Unreachable(err.to_string()))?;
            ctx.decode(&mut batch)
                .map_err(|err| InterpretError::Unreachable(err.to_string()))?;
            n_cur += 1;
        }

        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gbnf_quoted(name: &str) -> String {
        format!(r#""\"{name}\"""#)
    }

    fn serde_lowercase_name<T: Serialize>(value: T) -> String {
        serde_json::to_value(value)
            .unwrap()
            .as_str()
            .expect("enum serializes as a string")
            .to_string()
    }

    #[test]
    fn as_str_matches_serde_lowercase() {
        for direction in Direction::iter() {
            assert_eq!(direction.as_str(), serde_lowercase_name(direction));
        }
        for intent in Intent::iter() {
            assert_eq!(intent.as_str(), serde_lowercase_name(intent));
        }
        for item in ItemKind::iter() {
            assert_eq!(item.as_str(), serde_lowercase_name(item));
        }
        for fixture in FixtureKind::iter() {
            assert_eq!(fixture.as_str(), serde_lowercase_name(fixture));
        }
    }

    #[test]
    fn reply_gbnf_lists_every_json_name() {
        let grammar = reply_gbnf();
        for intent in Intent::iter() {
            assert!(
                grammar.contains(&gbnf_quoted(intent.as_str())),
                "missing intent {}",
                intent.as_str()
            );
            assert!(
                grammar.contains(&format!("{}-obj ::=", intent.as_str())),
                "missing object rule for {}",
                intent.as_str()
            );
        }
        for direction in Direction::iter() {
            assert!(
                grammar.contains(&gbnf_quoted(direction.as_str())),
                "missing direction {}",
                direction.as_str()
            );
        }
        for item in ItemKind::iter() {
            assert!(
                grammar.contains(&gbnf_quoted(item.as_str())),
                "missing item {}",
                item.as_str()
            );
        }
        for fixture in FixtureKind::iter() {
            assert!(
                grammar.contains(&gbnf_quoted(fixture.as_str())),
                "missing fixture {}",
                fixture.as_str()
            );
        }
        assert!(!grammar.contains(&gbnf_quoted("northwest")));
    }

    #[test]
    fn every_direction_json_ok() {
        for direction in Direction::iter() {
            let body = format!(
                r#"{{ "intent": "move", "direction": "{}" }}"#,
                direction.as_str()
            );
            assert_eq!(
                command_from_model_json(&body).unwrap(),
                Command::Move(direction)
            );
        }
    }

    #[test]
    fn take_chest_key_json_ok() {
        assert_eq!(
            command_from_model_json(r#"{ "intent": "take", "item": "chest key" }"#).unwrap(),
            Command::Take(ItemKind::ChestKey)
        );
    }

    #[test]
    fn open_chest_json_ok() {
        assert_eq!(
            command_from_model_json(r#"{ "intent": "open", "fixture": "chest" }"#).unwrap(),
            Command::Open(FixtureKind::Chest)
        );
    }

    #[test]
    fn inventory_json_ok() {
        assert_eq!(
            command_from_model_json(r#"{ "intent": "inventory" }"#).unwrap(),
            Command::Inventory
        );
    }

    #[test]
    fn none_intent_is_unusable() {
        assert!(command_from_model_json(r#"{ "intent": "none" }"#).is_err());
        assert!(command_from_model_json(r#"{ "intent": "none", "direction": "north" }"#).is_err());
    }

    #[test]
    fn move_without_direction_is_unusable() {
        assert!(command_from_model_json(r#"{ "intent": "move" }"#).is_err());
    }

    #[test]
    fn take_without_item_is_unusable() {
        assert!(command_from_model_json(r#"{ "intent": "take" }"#).is_err());
    }

    #[test]
    fn open_without_fixture_is_unusable() {
        assert!(command_from_model_json(r#"{ "intent": "open" }"#).is_err());
    }

    #[test]
    fn prose_is_unusable() {
        assert!(command_from_model_json("you walk south into mist").is_err());
    }

    #[test]
    fn missing_field_is_unusable() {
        assert!(command_from_model_json(r#"{}"#).is_err());
        assert!(command_from_model_json(r#"{ "foo": "south" }"#).is_err());
        assert!(command_from_model_json(r#"{ "direction": "south" }"#).is_err());
    }

    #[test]
    fn northwest_is_unusable() {
        assert!(
            command_from_model_json(r#"{ "intent": "move", "direction": "northwest" }"#).is_err()
        );
    }

    #[test]
    fn unknown_item_is_unusable() {
        assert!(command_from_model_json(r#"{ "intent": "take", "item": "key" }"#).is_err());
        assert!(command_from_model_json(r#"{ "intent": "take", "item": "lantern" }"#).is_err());
    }

    #[test]
    fn unknown_fixture_is_unusable() {
        assert!(command_from_model_json(r#"{ "intent": "open", "fixture": "door" }"#).is_err());
    }

    fn scratch_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tbrpg-resolve-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn env_file_wins_over_sidecar() {
        let dir = scratch_dir();
        let env_file = dir.join("custom.gguf");
        let sidecar = dir.join(SIDECAR_GGUF);
        std::fs::write(&env_file, b"env").unwrap();
        std::fs::write(&sidecar, b"side").unwrap();
        assert_eq!(
            resolve_model_path(Some(env_file.to_str().unwrap()), &dir).unwrap(),
            env_file
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sidecar_when_env_unset() {
        let dir = scratch_dir();
        let sidecar = dir.join(SIDECAR_GGUF);
        std::fs::write(&sidecar, b"side").unwrap();
        assert_eq!(resolve_model_path(None, &dir).unwrap(), sidecar);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_env_falls_back_to_sidecar() {
        let dir = scratch_dir();
        let sidecar = dir.join(SIDECAR_GGUF);
        std::fs::write(&sidecar, b"side").unwrap();
        assert_eq!(
            resolve_model_path(Some("/no/such/tbrpg-model.gguf"), &dir).unwrap(),
            sidecar
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn none_when_both_missing() {
        assert!(resolve_model_path(None, Path::new("/no/such/tbrpg-exe-dir")).is_none());
    }
}

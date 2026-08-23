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

use crate::action::Direction;

fn system_prompt() -> String {
    let dirs = join_english(Direction::iter().map(Direction::as_str));
    format!(
        "\
You classify a player's sentence in an empty void.
If they clearly ask to go a cardinal direction, set intent to move and direction to {dirs}.
If the text is filler, a typo, hesitation, key-noise, or does not ask to move, set intent to none.
Never invent a direction. Reply with JSON only."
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

/// GBNF twin of the model JSON. Built from Intent/Direction so a second
/// `accept()` after `sample()` (which already accepts) is still forbidden —
/// that emptied the grammar stacks and aborted.
fn reply_gbnf() -> String {
    format!(
        r#"root ::= "{{" ws "\"intent\"" ws ":" ws intent ws "," ws "\"direction\"" ws ":" ws direction ws "}}"
intent ::= {intent}
direction ::= {direction}
ws ::= [ \t\n]*
"#,
        intent = gbnf_json_string_alts(Intent::iter().map(Intent::as_str)),
        direction = gbnf_json_string_alts(Direction::iter().map(Direction::as_str)),
    )
}

fn gbnf_json_string_alts(names: impl IntoIterator<Item = &'static str>) -> String {
    names
        .into_iter()
        .map(|name| format!(r#""\"{name}\"""#))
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
    None,
}

impl Intent {
    fn as_str(self) -> &'static str {
        match self {
            Self::Move => "move",
            Self::None => "none",
        }
    }
}

#[derive(Deserialize)]
struct ModelReply {
    intent: Intent,
    #[serde(default)]
    direction: Option<Direction>,
}

pub fn direction_from_model_json(body: &str) -> Result<Direction, InterpretError> {
    let parsed: ModelReply =
        serde_json::from_str(body.trim()).map_err(|_| InterpretError::Unusable)?;
    match parsed.intent {
        Intent::None => Err(InterpretError::Unusable),
        Intent::Move => parsed.direction.ok_or(InterpretError::Unusable),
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

    pub fn interpret(&mut self, input: &str) -> Result<Direction, InterpretError> {
        let body = self.generate_json(input)?;
        direction_from_model_json(&body)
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
        }
        for direction in Direction::iter() {
            assert!(
                grammar.contains(&gbnf_quoted(direction.as_str())),
                "missing direction {}",
                direction.as_str()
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
            assert_eq!(direction_from_model_json(&body).unwrap(), direction);
        }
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

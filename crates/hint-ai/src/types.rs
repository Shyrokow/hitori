//! Shared serializable types for `hint-ai`, Tauri IPC, and the React UI.

use hint_core::document::WorkspaceDocument;
use serde::{Deserialize, Serialize};

/// Supported LLM provider backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AiProviderKind {
    /// Native Google Gemini Interactions API (`v1/interactions`).
    #[default]
    Gemini,
    /// Official OpenAI Chat Completions API.
    OpenAi,
    /// OpenRouter aggregator (OpenAI-compatible).
    OpenRouter,
    /// DeepSeek API (OpenAI-compatible).
    DeepSeek,
    /// Local Ollama server (`http://127.0.0.1:11434/v1`, no API key required).
    Ollama,
    /// Any custom OpenAI-compatible server (LM Studio, vLLM, corporate proxy, etc.).
    CustomOpenAi,
}

impl AiProviderKind {
    pub fn default_base_url(self) -> &'static str {
        match self {
            Self::Gemini => "https://generativelanguage.googleapis.com/v1",
            Self::OpenAi => "https://api.openai.com/v1",
            Self::OpenRouter => "https://openrouter.ai/api/v1",
            Self::DeepSeek => "https://api.deepseek.com/v1",
            Self::Ollama => "http://127.0.0.1:11434/v1",
            Self::CustomOpenAi => "http://127.0.0.1:1234/v1",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Self::Gemini => "gemini-4-hydrogen",
            Self::OpenAi => "gpt-4.1-mini",
            Self::OpenRouter => "google/gemini-2.5-flash",
            Self::DeepSeek => "deepseek-chat",
            Self::Ollama => "qwen2.5:14b",
            Self::CustomOpenAi => "local-model",
        }
    }

    pub fn label_ru(self) -> &'static str {
        match self {
            Self::Gemini => "Google Gemini",
            Self::OpenAi => "OpenAI",
            Self::OpenRouter => "OpenRouter",
            Self::DeepSeek => "DeepSeek",
            Self::Ollama => "Ollama (локально)",
            Self::CustomOpenAi => "Свой OpenAI-совместимый",
        }
    }

    pub fn requires_api_key(self) -> bool {
        !matches!(self, Self::Ollama | Self::CustomOpenAi)
    }

    pub fn preset_models(self) -> Vec<&'static str> {
        match self {
            Self::Gemini => vec![
                "gemini-4-hydrogen",
                "gemini-3.5-flash-lite",
                "gemma-4-31b-it",
                "gemini-4-neon",
                "gemini-4-carbon",
            ],
            Self::OpenAi => vec!["gpt-4.1-mini", "gpt-4.1", "gpt-4o", "o4-mini"],
            Self::OpenRouter => vec![
                "google/gemma-3-27b-it:free",
                "meta-llama/llama-3.3-70b-instruct:free",
                "google/gemini-2.5-flash",
                "anthropic/claude-sonnet-4",
            ],
            Self::DeepSeek => vec!["deepseek-chat", "deepseek-reasoner"],
            Self::Ollama => vec!["qwen2.5:14b", "qwen2.5:7b", "llama3.1:8b", "gemma3:12b"],
            Self::CustomOpenAi => vec!["local-model"],
        }
    }

    pub fn free_tier_hint_ru(self) -> &'static str {
        match self {
            Self::Gemini => {
                "Бесплатный ключ (Free Tier) в Google AI Studio — без карты для моделей Flash-Lite / Gemma"
            }
            Self::OpenRouter => {
                "Бесплатные модели с суффиксом :free (ключ OpenRouter создаётся бесплатно)"
            }
            Self::Ollama => {
                "100% бесплатно и оффлайн без ключей: установите Ollama и запустите ollama pull qwen2.5:14b"
            }
            Self::OpenAi => "Платный API по факту использования (platform.openai.com)",
            Self::DeepSeek => "Недорогой облачный API DeepSeek (platform.deepseek.com)",
            Self::CustomOpenAi => {
                "Любой OpenAI-совместимый сервер (LM Studio, vLLM или корпоративный прокси)"
            }
        }
    }

    pub fn key_url(self) -> &'static str {
        match self {
            Self::Gemini => "https://aistudio.google.com/apikey",
            Self::OpenAi => "https://platform.openai.com/api-keys",
            Self::OpenRouter => "https://openrouter.ai/keys",
            Self::DeepSeek => "https://platform.deepseek.com/api_keys",
            Self::Ollama => "https://ollama.com/download",
            Self::CustomOpenAi => "",
        }
    }
}

/// Metadata describing one provider preset for the Settings UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderPresetInfo {
    pub kind: AiProviderKind,
    pub label_ru: String,
    pub default_base_url: String,
    pub default_model: String,
    pub requires_api_key: bool,
    pub supports_vision: bool,
    pub preset_models: Vec<String>,
    pub free_tier_hint_ru: String,
    pub key_url: String,
}

/// Returns all supported provider presets in UI display order.
pub fn provider_presets() -> Vec<ProviderPresetInfo> {
    let all = [
        AiProviderKind::Gemini,
        AiProviderKind::OpenRouter,
        AiProviderKind::Ollama,
        AiProviderKind::OpenAi,
        AiProviderKind::DeepSeek,
        AiProviderKind::CustomOpenAi,
    ];
    all.into_iter()
        .map(|kind| ProviderPresetInfo {
            kind,
            label_ru: kind.label_ru().to_string(),
            default_base_url: kind.default_base_url().to_string(),
            default_model: kind.default_model().to_string(),
            requires_api_key: kind.requires_api_key(),
            supports_vision: !matches!(kind, AiProviderKind::DeepSeek),
            preset_models: kind
                .preset_models()
                .into_iter()
                .map(ToString::to_string)
                .collect(),
            free_tier_hint_ru: kind.free_tier_hint_ru().to_string(),
            key_url: kind.key_url().to_string(),
        })
        .collect()
}

/// User-supplied LLM configuration (kept strictly local on client).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AiConfig {
    pub provider: AiProviderKind,
    pub api_key: String,
    pub model: String,
    pub base_url: Option<String>,
    pub temperature: Option<f64>,
    pub max_tool_steps: usize,
    pub auto_apply: bool,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            provider: AiProviderKind::Gemini,
            api_key: String::new(),
            model: AiProviderKind::Gemini.default_model().to_string(),
            base_url: None,
            temperature: Some(0.2),
            max_tool_steps: 10,
            auto_apply: false,
        }
    }
}

impl AiConfig {
    pub fn effective_base_url(&self) -> String {
        let raw = self
            .base_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| self.provider.default_base_url());
        raw.trim_end_matches('/').to_string()
    }

    pub fn effective_model(&self) -> String {
        let trimmed = self.model.trim();
        if trimmed.is_empty() {
            self.provider.default_model().to_string()
        } else {
            trimmed.to_string()
        }
    }
}

/// Base64-encoded image attachment (screenshot of stream table, diagram, etc.).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatAttachment {
    pub mime_type: String,
    pub base64_data: String,
    #[serde(default)]
    pub filename: Option<String>,
}

/// Single chat message in conversation history.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    /// `"user"` or `"assistant"`.
    pub role: String,
    pub text: String,
    #[serde(default)]
    pub attachments: Vec<ChatAttachment>,
}

/// Compact audit trace for a single `hint-core` tool invocation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallTrace {
    pub tool_name: String,
    pub label_ru: String,
    pub is_mutating: bool,
    pub summary: String,
    pub success: bool,
}

/// Compact engineering KPI snapshot for Before/After comparison.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KpiSnapshot {
    pub num_streams: usize,
    pub num_utilities: usize,
    pub num_exchangers: usize,
    pub num_splits: usize,
    pub dt_min: f64,
    pub t_pinch_hot: Option<f64>,
    pub t_pinch_cold: Option<f64>,
    pub q_hot_min: f64,
    pub q_cold_min: f64,
    pub total_hot_utility: f64,
    pub total_cold_utility: f64,
    pub total_recuperated: f64,
    pub total_area: f64,
    pub total_capex: f64,
    pub total_opex: f64,
    pub total_annual_cost: f64,
    pub total_pinch_penalty: f64,
    pub error_count: usize,
    pub warning_count: usize,
    pub all_streams_complete: bool,
}

/// One human-readable proposed edit inside a validated changeset.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProposedAction {
    pub kind: String,
    pub description_ru: String,
}

/// Validated candidate document produced by mutating tools on a sandboxed copy.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProposedChangeSet {
    pub document: WorkspaceDocument,
    pub actions: Vec<ProposedAction>,
    pub before: KpiSnapshot,
    pub after: KpiSnapshot,
}

/// Input to one AI agent turn from the UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiTurnRequest {
    pub config: AiConfig,
    pub document: WorkspaceDocument,
    #[serde(default)]
    pub history: Vec<ChatMessage>,
    pub user_message: String,
    #[serde(default)]
    pub attachments: Vec<ChatAttachment>,
}

/// Complete output of one AI agent turn back to the UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiTurnResponse {
    pub reply: String,
    pub tool_traces: Vec<ToolCallTrace>,
    pub proposal: Option<ProposedChangeSet>,
    pub provider_label: String,
    pub model_used: String,
    pub total_tokens: Option<u64>,
}

/// Result of testing API key / server connectivity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiConnectionCheck {
    pub ok: bool,
    pub message: String,
    pub available_models: Vec<String>,
}

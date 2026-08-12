use std::{fs, path::Path, time::Duration};

use keyring::{Entry, Error as KeyringError};
use reqwest::{redirect::Policy, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::safe_fs;

pub const OPENAI_MODEL_ID: &str = "gpt-5.6-luna";
pub const OPENAI_PROVIDER_ID: &str = "openai";
pub const XAI_MODEL_ID: &str = "grok-4.3";
pub const XAI_PROVIDER_ID: &str = "xai";
pub const QWEN_MODEL_ID: &str = "qwen3.7-plus";
pub const QWEN_PROVIDER_ID: &str = "alibaba_model_studio";
pub const GEMINI_MODEL_ID: &str = "gemini-3.6-flash";
pub const GEMINI_PROVIDER_ID: &str = "google_gemini";
pub const ANTHROPIC_MODEL_ID: &str = "claude-haiku-4-5-20251001";
pub const ANTHROPIC_PROVIDER_ID: &str = "anthropic_claude";
pub const LM_STUDIO_PROVIDER_ID: &str = "lm_studio";
const OPENAI_SENDABLE_MODELS: [(&str, &str); 3] = [
    (OPENAI_MODEL_ID, "GPT-5.6 Luna"),
    ("gpt-5.6-terra", "GPT-5.6 Terra"),
    ("gpt-5.6-sol", "GPT-5.6 Sol"),
];
// Keep this stable for compatibility with existing Keychain entries. It does not
// need to match the application bundle identifier.
const KEYCHAIN_SERVICE: &str = "dev.fworkbench.app";
const OPENAI_MODELS_URL: &str = "https://api.openai.com/v1/models";
const OPENAI_RESPONSES_URL: &str = "https://api.openai.com/v1/responses";
const XAI_MODELS_URL: &str = "https://api.x.ai/v1/language-models";
const XAI_RESPONSES_URL: &str = "https://api.x.ai/v1/responses";
const XAI_MAX_OUTPUT_TOKENS: u32 = 512;
const QWEN_MAX_OUTPUT_TOKENS: u32 = 512;
const QWEN_TOKYO_HOST_SUFFIX: &str = ".ap-northeast-1.maas.aliyuncs.com";
const GEMINI_MODELS_URL: &str = "https://generativelanguage.googleapis.com/v1beta/openai/models";
const GEMINI_CHAT_URL: &str =
    "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions";
const GEMINI_MAX_OUTPUT_TOKENS: u32 = 512;
const ANTHROPIC_MODELS_URL: &str = "https://api.anthropic.com/v1/models?limit=1000";
const ANTHROPIC_MESSAGES_URL: &str = "https://api.anthropic.com/v1/messages";
const ANTHROPIC_API_VERSION: &str = "2023-06-01";
const ANTHROPIC_MAX_OUTPUT_TOKENS: u32 = 2048;
const LM_STUDIO_BASE_URL: &str = "http://127.0.0.1:1234";
const LM_STUDIO_MODELS_URL: &str = "http://127.0.0.1:1234/api/v1/models";
const LM_STUDIO_CHAT_URL: &str = "http://127.0.0.1:1234/v1/chat/completions";
const LM_STUDIO_MAX_OUTPUT_TOKENS: u32 = 512;

#[derive(Clone, Deserialize, Serialize)]
pub struct ModelSummary {
    pub id: String,
    pub created: Option<i64>,
    pub owned_by: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct ModelCacheFile {
    pub provider: String,
    pub fetched_at_unix: i64,
    pub models: Vec<ModelSummary>,
}

#[derive(Serialize)]
pub struct ModelCacheStatus {
    pub provider: String,
    pub fetched_at_unix: Option<i64>,
    pub expires_at_unix: Option<i64>,
    pub expired: bool,
    pub cache_days: u32,
    pub models: Vec<ModelSummary>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ConversationTurn {
    pub message_id: String,
    pub thread_turn: usize,
    pub prompt_body: String,
    pub response_text: String,
}

#[derive(Clone, Serialize)]
pub struct ProviderResponse {
    pub provider: String,
    pub response_id: Option<String>,
    pub model_id: String,
    pub response_text: String,
    pub finish_reason: Option<String>,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub reasoning_tokens: Option<i64>,
    pub total_tokens: Option<i64>,
}

#[derive(Clone, Serialize)]
pub struct LocalModelSummary {
    pub id: String,
    pub display_name: String,
    pub quantization: Option<String>,
    pub size_bytes: u64,
    pub context_length: Option<u64>,
    pub reasoning_options: Vec<String>,
}

#[derive(Serialize)]
pub struct LocalProviderStatus {
    pub available: bool,
    pub provider: String,
    pub endpoint: String,
    pub models: Vec<LocalModelSummary>,
    pub notice: Option<String>,
}

#[derive(Clone)]
pub struct ValidatedTarget {
    pub provider: String,
    pub provider_name: String,
    pub model_id: String,
    pub model_name: String,
    pub endpoint_label: String,
    pub reasoning_label: String,
    pub max_output_tokens: u32,
    pub requires_api_key: bool,
}

#[derive(Deserialize)]
struct ModelsResponse {
    data: Vec<ModelSummary>,
}

#[derive(Deserialize)]
struct XaiModelsResponse {
    models: Vec<ModelSummary>,
}

#[derive(Deserialize)]
struct LmStudioModelsResponse {
    models: Vec<LmStudioModel>,
}

#[derive(Deserialize)]
struct LmStudioModel {
    #[serde(rename = "type")]
    model_type: String,
    display_name: String,
    quantization: Option<LmStudioQuantization>,
    size_bytes: u64,
    loaded_instances: Vec<LmStudioLoadedInstance>,
    capabilities: Option<LmStudioCapabilities>,
}

#[derive(Deserialize)]
struct LmStudioQuantization {
    name: String,
}

#[derive(Deserialize)]
struct LmStudioLoadedInstance {
    id: String,
    config: LmStudioLoadedConfig,
}

#[derive(Deserialize)]
struct LmStudioLoadedConfig {
    context_length: Option<u64>,
}

#[derive(Deserialize)]
struct LmStudioCapabilities {
    reasoning: Option<LmStudioReasoningCapabilities>,
}

#[derive(Deserialize)]
struct LmStudioReasoningCapabilities {
    allowed_options: Vec<String>,
}

fn provider_label(provider: &str) -> Result<&'static str, String> {
    match provider {
        OPENAI_PROVIDER_ID => Ok("OpenAI"),
        XAI_PROVIDER_ID => Ok("xAI"),
        QWEN_PROVIDER_ID => Ok("Alibaba Cloud Model Studio"),
        GEMINI_PROVIDER_ID => Ok("Google Gemini"),
        ANTHROPIC_PROVIDER_ID => Ok("Anthropic Claude"),
        _ => Err("APIキーを保存できないProviderです".to_string()),
    }
}

fn keychain_account(provider: &str) -> Result<&'static str, String> {
    match provider {
        OPENAI_PROVIDER_ID => Ok("openai-api-key"),
        XAI_PROVIDER_ID => Ok("xai-api-key"),
        QWEN_PROVIDER_ID => Ok("alibaba-model-studio-api-key"),
        GEMINI_PROVIDER_ID => Ok("google-gemini-api-key"),
        ANTHROPIC_PROVIDER_ID => Ok("anthropic-claude-api-key"),
        _ => Err("APIキーを保存できないProviderです".to_string()),
    }
}

fn keychain_entry(provider: &str) -> Result<Entry, String> {
    Entry::new(KEYCHAIN_SERVICE, keychain_account(provider)?)
        .map_err(|_| "macOS Keychainへ接続できませんでした".to_string())
}

pub fn api_key_is_saved(provider: &str) -> Result<bool, String> {
    match keychain_entry(provider)?.get_password() {
        Ok(value) => Ok(!value.trim().is_empty()),
        Err(KeyringError::NoEntry) => Ok(false),
        Err(_) => Err("macOS KeychainのAPIキー状態を確認できませんでした".to_string()),
    }
}

pub fn save_api_key(provider: &str, value: String) -> Result<(), String> {
    provider_label(provider)?;
    let value = value.trim();
    if value.is_empty() {
        return Err("APIキーを入力してください".to_string());
    }
    keychain_entry(provider)?
        .set_password(value)
        .map_err(|_| "APIキーをmacOS Keychainへ保存できませんでした".to_string())
}

pub fn delete_api_key(provider: &str) -> Result<(), String> {
    provider_label(provider)?;
    match keychain_entry(provider)?.delete_credential() {
        Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
        Err(_) => Err("macOS KeychainからAPIキーを削除できませんでした".to_string()),
    }
}

fn load_api_key(provider: &str) -> Result<String, String> {
    let label = provider_label(provider)?;
    match keychain_entry(provider)?.get_password() {
        Ok(value) if !value.trim().is_empty() => Ok(value),
        Ok(_) | Err(KeyringError::NoEntry) => {
            Err(format!("先に{label} APIキーをKeychainへ保存してください"))
        }
        Err(_) => Err("macOS KeychainからAPIキーを読み込めませんでした".to_string()),
    }
}

pub fn load_model_cache(
    path: &Path,
    provider: &str,
    cache_days: u32,
    now: i64,
) -> Result<ModelCacheStatus, String> {
    if !path.exists() {
        return Ok(ModelCacheStatus {
            provider: provider.to_string(),
            fetched_at_unix: None,
            expires_at_unix: None,
            expired: false,
            cache_days,
            models: Vec::new(),
        });
    }
    let label = provider_label(provider)?;
    let text = fs::read_to_string(path)
        .map_err(|_| format!("{label}モデル一覧キャッシュを読み込めませんでした"))?;
    let cache: ModelCacheFile = serde_json::from_str(&text).map_err(|_| {
        format!("{label}モデル一覧キャッシュの形式を読めませんでした。ファイルを確認してください")
    })?;
    if cache.provider != provider {
        return Err(format!(
            "{label}モデル一覧キャッシュのProviderが一致しません"
        ));
    }
    let expires_at = cache
        .fetched_at_unix
        .saturating_add(i64::from(cache_days).saturating_mul(86_400));
    Ok(ModelCacheStatus {
        provider: provider.to_string(),
        fetched_at_unix: Some(cache.fetched_at_unix),
        expires_at_unix: Some(expires_at),
        expired: now >= expires_at,
        cache_days,
        models: cache.models,
    })
}

pub async fn refresh_model_cache(path: &Path, provider: &str, now: i64) -> Result<(), String> {
    let label = provider_label(provider)?;
    let models_url = match provider {
        OPENAI_PROVIDER_ID => OPENAI_MODELS_URL,
        XAI_PROVIDER_ID => XAI_MODELS_URL,
        GEMINI_PROVIDER_ID => GEMINI_MODELS_URL,
        ANTHROPIC_PROVIDER_ID => ANTHROPIC_MODELS_URL,
        _ => return Err("モデル一覧を取得できないProviderです".to_string()),
    };
    let api_key = load_api_key(provider)?;
    let client = http_client(Duration::from_secs(30))?;
    let request = client.get(models_url);
    let request = if provider == ANTHROPIC_PROVIDER_ID {
        request
            .header("x-api-key", api_key)
            .header("anthropic-version", ANTHROPIC_API_VERSION)
    } else {
        request.bearer_auth(api_key)
    };
    let response = request
        .send()
        .await
        .map_err(|_| format!("{label}のモデル一覧へ接続できませんでした"))?;
    let status = response.status();
    let value: Value = response
        .json()
        .await
        .map_err(|_| format!("{label}のモデル一覧応答を読み取れませんでした"))?;
    if !status.is_success() {
        return Err(provider_error(
            "モデル一覧を取得できませんでした",
            status,
            &value,
        ));
    }
    let mut models = match provider {
        OPENAI_PROVIDER_ID => {
            let mut models = serde_json::from_value::<ModelsResponse>(value)
                .map_err(|_| "OpenAIのモデル一覧形式を読み取れませんでした".to_string())?
                .data;
            models.retain(|model| !model.id.to_ascii_lowercase().contains("sora"));
            models
        }
        XAI_PROVIDER_ID => {
            serde_json::from_value::<XaiModelsResponse>(value)
                .map_err(|_| "xAIのLanguage Model一覧形式を読み取れませんでした".to_string())?
                .models
        }
        GEMINI_PROVIDER_ID => {
            serde_json::from_value::<ModelsResponse>(value)
                .map_err(|_| "Google Geminiのモデル一覧形式を読み取れませんでした".to_string())?
                .data
        }
        ANTHROPIC_PROVIDER_ID => {
            serde_json::from_value::<ModelsResponse>(value)
                .map_err(|_| "Anthropic Claudeのモデル一覧形式を読み取れませんでした".to_string())?
                .data
        }
        _ => unreachable!(),
    };
    models.sort_by(|left, right| left.id.cmp(&right.id));
    models.dedup_by(|left, right| left.id == right.id);

    let cache = ModelCacheFile {
        provider: provider.to_string(),
        fetched_at_unix: now,
        models,
    };
    let parent = path
        .parent()
        .ok_or_else(|| "モデル一覧キャッシュの保存先を確認できませんでした".to_string())?;
    fs::create_dir_all(parent)
        .map_err(|_| "ProviderCacheフォルダを作成できませんでした".to_string())?;
    let text = serde_json::to_string_pretty(&cache)
        .map_err(|_| "モデル一覧キャッシュを保存する内容を作れませんでした".to_string())?;
    safe_fs::atomic_write(path, format!("{text}\n").as_bytes())
        .map_err(|_| format!("{label}モデル一覧キャッシュを保存できませんでした"))
}

pub async fn local_provider_status() -> Result<LocalProviderStatus, String> {
    let client = http_client(Duration::from_secs(5))?;
    let response = match client.get(LM_STUDIO_MODELS_URL).send().await {
        Ok(response) => response,
        Err(_) => {
            return Ok(LocalProviderStatus {
                available: false,
                provider: LM_STUDIO_PROVIDER_ID.to_string(),
                endpoint: LM_STUDIO_BASE_URL.to_string(),
                models: Vec::new(),
                notice: Some(
                    "LM StudioのLocal Serverを起動し、使うModelをロードしてください".to_string(),
                ),
            })
        }
    };
    if !response.status().is_success() {
        return Ok(LocalProviderStatus {
            available: false,
            provider: LM_STUDIO_PROVIDER_ID.to_string(),
            endpoint: LM_STUDIO_BASE_URL.to_string(),
            models: Vec::new(),
            notice: Some("LM StudioのModel一覧を取得できませんでした".to_string()),
        });
    }
    let response: LmStudioModelsResponse = match response.json().await {
        Ok(response) => response,
        Err(_) => {
            return Ok(LocalProviderStatus {
                available: false,
                provider: LM_STUDIO_PROVIDER_ID.to_string(),
                endpoint: LM_STUDIO_BASE_URL.to_string(),
                models: Vec::new(),
                notice: Some("LM StudioのModel一覧を読み取れませんでした".to_string()),
            })
        }
    };
    let models = loaded_local_models(response);
    Ok(LocalProviderStatus {
        available: true,
        provider: LM_STUDIO_PROVIDER_ID.to_string(),
        endpoint: LM_STUDIO_BASE_URL.to_string(),
        notice: models
            .is_empty()
            .then(|| "LM Studioで送信に使うLLMをロードしてください".to_string()),
        models,
    })
}

fn loaded_local_models(response: LmStudioModelsResponse) -> Vec<LocalModelSummary> {
    let mut models = response
        .models
        .into_iter()
        .filter(|model| model.model_type == "llm" && !model.loaded_instances.is_empty())
        .map(|model| {
            let loaded = &model.loaded_instances[0];
            LocalModelSummary {
                id: loaded.id.clone(),
                display_name: model.display_name,
                quantization: model.quantization.map(|item| item.name),
                size_bytes: model.size_bytes,
                context_length: loaded.config.context_length,
                reasoning_options: model
                    .capabilities
                    .and_then(|item| item.reasoning)
                    .map(|item| item.allowed_options)
                    .unwrap_or_default(),
            }
        })
        .collect::<Vec<_>>();
    models.sort_by(|left, right| left.display_name.cmp(&right.display_name));
    models
}

fn openai_model_name(model_id: &str) -> Option<&'static str> {
    OPENAI_SENDABLE_MODELS
        .iter()
        .find_map(|(id, name)| (*id == model_id).then_some(*name))
}

fn xai_model_name(model_id: &str) -> Option<&'static str> {
    (model_id == XAI_MODEL_ID).then_some("Grok 4.3")
}

fn qwen_model_name(model_id: &str) -> Option<&'static str> {
    (model_id == QWEN_MODEL_ID).then_some("Qwen 3.7 Plus")
}

fn gemini_model_name(model_id: &str) -> Option<&'static str> {
    (model_id == GEMINI_MODEL_ID).then_some("Gemini 3.6 Flash")
}

fn anthropic_model_name(model_id: &str) -> Option<&'static str> {
    (model_id == ANTHROPIC_MODEL_ID).then_some("Claude Haiku 4.5")
}

pub fn normalize_qwen_workspace_id(workspace_id: &str) -> Result<String, String> {
    let workspace_id = workspace_id.trim();
    if workspace_id.is_empty() {
        return Err("Alibaba Cloud Model StudioのWorkspace IDを入力してください".to_string());
    }
    if workspace_id.starts_with("sk-") {
        return Err(
            "APIキーらしき値はWorkspace IDとして保存しません。ConsoleのWorkspace ID（ws-...／llm-...）を入力し、誤って貼り付けたAPIキーはConsoleで再発行してください"
                .to_string(),
        );
    }
    if workspace_id.len() > 63
        || !(workspace_id.starts_with("ws-") || workspace_id.starts_with("llm-"))
        || workspace_id.ends_with('-')
        || !workspace_id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err(
            "Workspace IDはConsoleに表示されたws-...または旧形式llm-...を入力してください。使用できる文字は半角英小文字・数字・ハイフンです"
                .to_string(),
        );
    }
    Ok(workspace_id.to_string())
}

pub fn qwen_endpoint(workspace_id: &str) -> Result<String, String> {
    let workspace_id = normalize_qwen_workspace_id(workspace_id)?;
    Ok(format!(
        "https://{workspace_id}{QWEN_TOKYO_HOST_SUFFIX}/compatible-mode/v1/chat/completions"
    ))
}

pub async fn validate_target(
    provider: &str,
    model_id: &str,
    workspace_id: Option<&str>,
) -> Result<ValidatedTarget, String> {
    match provider {
        OPENAI_PROVIDER_ID => {
            let model_name = openai_model_name(model_id).ok_or_else(|| {
                "現在OpenAIで送信できるModelはGPT-5.6 Luna／Terra／Solです".to_string()
            })?;
            Ok(ValidatedTarget {
                provider: OPENAI_PROVIDER_ID.to_string(),
                provider_name: "OpenAI".to_string(),
                model_id: model_id.to_string(),
                model_name: model_name.to_string(),
                endpoint_label: "OpenAI API".to_string(),
                reasoning_label: "low".to_string(),
                max_output_tokens: 8192,
                requires_api_key: true,
            })
        }
        XAI_PROVIDER_ID => {
            let model_name = xai_model_name(model_id)
                .ok_or_else(|| "現在xAIで文章送信できるModelはGrok 4.3だけです".to_string())?;
            Ok(ValidatedTarget {
                provider: XAI_PROVIDER_ID.to_string(),
                provider_name: "xAI".to_string(),
                model_id: XAI_MODEL_ID.to_string(),
                model_name: model_name.to_string(),
                endpoint_label: "xAI API".to_string(),
                reasoning_label: "none".to_string(),
                max_output_tokens: XAI_MAX_OUTPUT_TOKENS,
                requires_api_key: true,
            })
        }
        QWEN_PROVIDER_ID => {
            let model_name = qwen_model_name(model_id).ok_or_else(|| {
                "現在Alibaba Cloud Model Studioで文章送信できるModelはQwen 3.7 Plusだけです"
                    .to_string()
            })?;
            let workspace_id = normalize_qwen_workspace_id(workspace_id.unwrap_or_default())?;
            Ok(ValidatedTarget {
                provider: QWEN_PROVIDER_ID.to_string(),
                provider_name: "Alibaba Cloud Model Studio".to_string(),
                model_id: QWEN_MODEL_ID.to_string(),
                model_name: model_name.to_string(),
                endpoint_label: format!("Japan (Tokyo) · {workspace_id}"),
                reasoning_label: "off".to_string(),
                max_output_tokens: QWEN_MAX_OUTPUT_TOKENS,
                requires_api_key: true,
            })
        }
        GEMINI_PROVIDER_ID => {
            let model_name = gemini_model_name(model_id).ok_or_else(|| {
                "現在Google Geminiで文章送信できるModelはGemini 3.6 Flashだけです".to_string()
            })?;
            Ok(ValidatedTarget {
                provider: GEMINI_PROVIDER_ID.to_string(),
                provider_name: "Google Gemini".to_string(),
                model_id: GEMINI_MODEL_ID.to_string(),
                model_name: model_name.to_string(),
                endpoint_label: "Gemini Developer API".to_string(),
                reasoning_label: "minimal".to_string(),
                max_output_tokens: GEMINI_MAX_OUTPUT_TOKENS,
                requires_api_key: true,
            })
        }
        ANTHROPIC_PROVIDER_ID => {
            let model_name = anthropic_model_name(model_id).ok_or_else(|| {
                "現在Anthropic Claudeで文章送信できるModelはClaude Haiku 4.5の固定Snapshotだけです"
                    .to_string()
            })?;
            Ok(ValidatedTarget {
                provider: ANTHROPIC_PROVIDER_ID.to_string(),
                provider_name: "Anthropic Claude".to_string(),
                model_id: ANTHROPIC_MODEL_ID.to_string(),
                model_name: model_name.to_string(),
                endpoint_label: "Anthropic Messages API".to_string(),
                reasoning_label: "off".to_string(),
                max_output_tokens: ANTHROPIC_MAX_OUTPUT_TOKENS,
                requires_api_key: true,
            })
        }
        LM_STUDIO_PROVIDER_ID => {
            let status = local_provider_status().await?;
            if !status.available {
                return Err(status
                    .notice
                    .unwrap_or_else(|| "LM StudioのLocal Serverへ接続できません".to_string()));
            }
            let model = status
                .models
                .into_iter()
                .find(|model| model.id == model_id)
                .ok_or_else(|| {
                    "選んだLOCAL Modelは現在ロードされていません。LM Studioで確認してください"
                        .to_string()
                })?;
            Ok(ValidatedTarget {
                provider: LM_STUDIO_PROVIDER_ID.to_string(),
                provider_name: "LM Studio（LOCAL）".to_string(),
                model_id: model.id,
                model_name: model.display_name,
                endpoint_label: "127.0.0.1:1234".to_string(),
                reasoning_label: "off".to_string(),
                max_output_tokens: LM_STUDIO_MAX_OUTPUT_TOKENS,
                requires_api_key: false,
            })
        }
        _ => Err("未対応のProviderは送信先にできません".to_string()),
    }
}

pub async fn send_response(
    provider: &str,
    model_id: &str,
    system_prompt: &str,
    prompt_body: &str,
    history: &[ConversationTurn],
    workspace_id: Option<&str>,
) -> Result<ProviderResponse, String> {
    match provider {
        OPENAI_PROVIDER_ID => {
            validate_target(provider, model_id, workspace_id).await?;
            send_openai_response(model_id, system_prompt, prompt_body, history).await
        }
        XAI_PROVIDER_ID => {
            validate_target(provider, model_id, workspace_id).await?;
            send_xai_response(model_id, system_prompt, prompt_body, history).await
        }
        QWEN_PROVIDER_ID => {
            validate_target(provider, model_id, workspace_id).await?;
            send_qwen_response(
                model_id,
                system_prompt,
                prompt_body,
                history,
                workspace_id.unwrap_or_default(),
            )
            .await
        }
        GEMINI_PROVIDER_ID => {
            validate_target(provider, model_id, workspace_id).await?;
            send_gemini_response(model_id, system_prompt, prompt_body, history).await
        }
        ANTHROPIC_PROVIDER_ID => {
            validate_target(provider, model_id, workspace_id).await?;
            send_anthropic_response(model_id, system_prompt, prompt_body, history).await
        }
        LM_STUDIO_PROVIDER_ID => {
            validate_target(provider, model_id, workspace_id).await?;
            send_lm_studio_response(model_id, system_prompt, prompt_body, history).await
        }
        _ => Err("未対応のProviderは送信できません".to_string()),
    }
}

async fn send_anthropic_response(
    model_id: &str,
    system_prompt: &str,
    prompt_body: &str,
    history: &[ConversationTurn],
) -> Result<ProviderResponse, String> {
    let api_key = load_api_key(ANTHROPIC_PROVIDER_ID)?;
    let request = build_anthropic_request(model_id, system_prompt, prompt_body, history);
    let client = http_client(Duration::from_secs(180))?;
    let response = client
        .post(ANTHROPIC_MESSAGES_URL)
        .header("x-api-key", api_key)
        .header("anthropic-version", ANTHROPIC_API_VERSION)
        .json(&request)
        .send()
        .await
        .map_err(|_| "Anthropic Claudeへ接続できませんでした。自動再試行はしません".to_string())?;
    let status = response.status();
    let value: Value = response.json().await.map_err(|_| {
        "Anthropic Claudeの応答を読み取れませんでした。送信履歴には保存していません".to_string()
    })?;
    if !status.is_success() {
        let prefix = match status {
            StatusCode::PAYMENT_REQUIRED | StatusCode::FORBIDDEN => {
                "Anthropic Claudeへの送信が拒否されました。残高・利用上限・APIキー権限をClaude Consoleで確認してください"
            }
            StatusCode::TOO_MANY_REQUESTS => {
                "Anthropic Claudeへの送信が制限されました。自動再試行はしません"
            }
            _ => "Anthropic Claudeへの送信に失敗しました",
        };
        return Err(provider_error(prefix, status, &value));
    }
    parse_anthropic_response(&value, model_id)
}

fn build_anthropic_request(
    model_id: &str,
    system_prompt: &str,
    prompt_body: &str,
    history: &[ConversationTurn],
) -> Value {
    let mut messages = Vec::with_capacity(history.len().saturating_mul(2).saturating_add(1));
    for turn in history {
        messages.push(json!({"role": "user", "content": turn.prompt_body}));
        messages.push(json!({"role": "assistant", "content": turn.response_text}));
    }
    messages.push(json!({"role": "user", "content": prompt_body}));

    let mut request = json!({
        "model": model_id,
        "messages": messages,
        "max_tokens": ANTHROPIC_MAX_OUTPUT_TOKENS,
        "stream": false
    });
    if !system_prompt.trim().is_empty() {
        request["system"] = Value::String(system_prompt.to_string());
    }
    request
}

fn parse_anthropic_response(
    value: &Value,
    fallback_model_id: &str,
) -> Result<ProviderResponse, String> {
    let response_text = value
        .get("content")
        .and_then(Value::as_array)
        .map(|content| {
            content
                .iter()
                .filter(|item| item.get("type").and_then(Value::as_str) == Some("text"))
                .filter_map(|item| item.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| {
            "Anthropic Claudeの応答本文が空でした。送信履歴には保存していません".to_string()
        })?;
    let usage = value.get("usage");
    let input_tokens = usage
        .and_then(|item| item.get("input_tokens"))
        .and_then(Value::as_i64);
    let output_tokens = usage
        .and_then(|item| item.get("output_tokens"))
        .and_then(Value::as_i64);
    let total_tokens = match (input_tokens, output_tokens) {
        (Some(input), Some(output)) => Some(input.saturating_add(output)),
        _ => None,
    };
    Ok(ProviderResponse {
        provider: ANTHROPIC_PROVIDER_ID.to_string(),
        response_id: value
            .get("id")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        model_id: value
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or(fallback_model_id)
            .to_string(),
        response_text,
        finish_reason: value
            .get("stop_reason")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        input_tokens,
        output_tokens,
        reasoning_tokens: None,
        total_tokens,
    })
}

async fn send_gemini_response(
    model_id: &str,
    system_prompt: &str,
    prompt_body: &str,
    history: &[ConversationTurn],
) -> Result<ProviderResponse, String> {
    let api_key = load_api_key(GEMINI_PROVIDER_ID)?;
    let request = build_gemini_request(model_id, system_prompt, prompt_body, history);
    let client = http_client(Duration::from_secs(180))?;
    let response = client
        .post(GEMINI_CHAT_URL)
        .bearer_auth(api_key)
        .json(&request)
        .send()
        .await
        .map_err(|_| "Google Geminiへ接続できませんでした。自動再試行はしません".to_string())?;
    let status = response.status();
    let value: Value = response.json().await.map_err(|_| {
        "Google Geminiの応答を読み取れませんでした。送信履歴には保存していません".to_string()
    })?;
    if !status.is_success() {
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(format!(
                "Google Geminiへの送信が制限されました（429）。無料枠・レート上限・契約状態をGoogle AI Studioで確認してください。送信履歴には保存していません{}",
                provider_error_detail(&value)
            ));
        }
        return Err(provider_error(
            "Google Geminiへの送信に失敗しました",
            status,
            &value,
        ));
    }
    parse_chat_completions_response(&value, GEMINI_PROVIDER_ID, model_id, "Google Gemini")
}

fn build_gemini_request(
    model_id: &str,
    system_prompt: &str,
    prompt_body: &str,
    history: &[ConversationTurn],
) -> Value {
    let mut messages = Vec::with_capacity(history.len().saturating_mul(2).saturating_add(2));
    if !system_prompt.trim().is_empty() {
        messages.push(json!({"role": "system", "content": system_prompt}));
    }
    for turn in history {
        messages.push(json!({"role": "user", "content": turn.prompt_body}));
        messages.push(json!({"role": "assistant", "content": turn.response_text}));
    }
    messages.push(json!({"role": "user", "content": prompt_body}));
    json!({
        "model": model_id,
        "messages": messages,
        "reasoning_effort": "minimal",
        "max_tokens": GEMINI_MAX_OUTPUT_TOKENS,
        "stream": false
    })
}

async fn send_qwen_response(
    model_id: &str,
    system_prompt: &str,
    prompt_body: &str,
    history: &[ConversationTurn],
    workspace_id: &str,
) -> Result<ProviderResponse, String> {
    let api_key = load_api_key(QWEN_PROVIDER_ID)?;
    let endpoint = qwen_endpoint(workspace_id)?;
    let request = build_qwen_request(model_id, system_prompt, prompt_body, history);
    let client = http_client(Duration::from_secs(180))?;
    let response = client
        .post(endpoint)
        .bearer_auth(api_key)
        .json(&request)
        .send()
        .await
        .map_err(|_| {
            "Alibaba Cloud Model Studioへ接続できませんでした。自動再試行はしません".to_string()
        })?;
    let status = response.status();
    let value: Value = response.json().await.map_err(|_| {
        "Alibaba Cloud Model Studioの応答を読み取れませんでした。送信履歴には保存していません"
            .to_string()
    })?;
    if !status.is_success() {
        if status == StatusCode::FORBIDDEN {
            return Err(format!(
                "Alibaba Cloud Model Studioへの送信が拒否されました（403）。権限・残高・Console側の停止設定などを確認してください。Workbenchは無料枠や課金状態を判定・変更しません。送信履歴には保存していません{}",
                provider_error_detail(&value)
            ));
        }
        return Err(provider_error(
            "Alibaba Cloud Model Studioへの送信に失敗しました",
            status,
            &value,
        ));
    }
    parse_chat_completions_response(
        &value,
        QWEN_PROVIDER_ID,
        model_id,
        "Alibaba Cloud Model Studio",
    )
}

fn build_qwen_request(
    model_id: &str,
    system_prompt: &str,
    prompt_body: &str,
    history: &[ConversationTurn],
) -> Value {
    let mut messages = Vec::with_capacity(history.len().saturating_mul(2).saturating_add(2));
    if !system_prompt.trim().is_empty() {
        messages.push(json!({"role": "system", "content": system_prompt}));
    }
    for turn in history {
        messages.push(json!({"role": "user", "content": turn.prompt_body}));
        messages.push(json!({"role": "assistant", "content": turn.response_text}));
    }
    messages.push(json!({"role": "user", "content": prompt_body}));
    json!({
        "model": model_id,
        "messages": messages,
        "enable_thinking": false,
        "max_tokens": QWEN_MAX_OUTPUT_TOKENS,
        "stream": false
    })
}

async fn send_openai_response(
    model_id: &str,
    system_prompt: &str,
    prompt_body: &str,
    history: &[ConversationTurn],
) -> Result<ProviderResponse, String> {
    let api_key = load_api_key(OPENAI_PROVIDER_ID)?;
    let request = build_openai_request(model_id, system_prompt, prompt_body, history);

    let client = http_client(Duration::from_secs(180))?;
    let response = client
        .post(OPENAI_RESPONSES_URL)
        .bearer_auth(api_key)
        .json(&request)
        .send()
        .await
        .map_err(|_| "OpenAIへ接続できませんでした。自動再試行はしません".to_string())?;
    let status = response.status();
    let value: Value = response.json().await.map_err(|_| {
        "OpenAIの応答を読み取れませんでした。送信履歴には保存していません".to_string()
    })?;
    if !status.is_success() {
        return Err(provider_error(
            "OpenAIへの送信に失敗しました",
            status,
            &value,
        ));
    }

    let response_text = extract_output_text(&value)
        .ok_or_else(|| "OpenAIの応答本文が空でした。送信履歴には保存していません".to_string())?;
    let usage = value.get("usage");
    Ok(ProviderResponse {
        provider: OPENAI_PROVIDER_ID.to_string(),
        response_id: value
            .get("id")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        model_id: value
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or(model_id)
            .to_string(),
        response_text,
        finish_reason: value
            .get("status")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        input_tokens: usage
            .and_then(|item| item.get("input_tokens"))
            .and_then(Value::as_i64),
        output_tokens: usage
            .and_then(|item| item.get("output_tokens"))
            .and_then(Value::as_i64),
        reasoning_tokens: usage
            .and_then(|item| item.pointer("/output_tokens_details/reasoning_tokens"))
            .and_then(Value::as_i64),
        total_tokens: usage
            .and_then(|item| item.get("total_tokens"))
            .and_then(Value::as_i64),
    })
}

async fn send_xai_response(
    model_id: &str,
    system_prompt: &str,
    prompt_body: &str,
    history: &[ConversationTurn],
) -> Result<ProviderResponse, String> {
    let api_key = load_api_key(XAI_PROVIDER_ID)?;
    let request = build_xai_request(model_id, system_prompt, prompt_body, history);
    let client = http_client(Duration::from_secs(180))?;
    let response = client
        .post(XAI_RESPONSES_URL)
        .bearer_auth(api_key)
        .json(&request)
        .send()
        .await
        .map_err(|_| "xAIへ接続できませんでした。自動再試行はしません".to_string())?;
    let status = response.status();
    let value: Value = response
        .json()
        .await
        .map_err(|_| "xAIの応答を読み取れませんでした。送信履歴には保存していません".to_string())?;
    if !status.is_success() {
        return Err(provider_error("xAIへの送信に失敗しました", status, &value));
    }

    parse_responses_api_response(&value, XAI_PROVIDER_ID, model_id, "xAI")
}

fn build_xai_request(
    model_id: &str,
    system_prompt: &str,
    prompt_body: &str,
    history: &[ConversationTurn],
) -> Value {
    let mut input = Vec::with_capacity(history.len().saturating_mul(2).saturating_add(2));
    if !system_prompt.trim().is_empty() {
        input.push(json!({"role": "system", "content": system_prompt}));
    }
    for turn in history {
        input.push(json!({"role": "user", "content": turn.prompt_body}));
        input.push(json!({"role": "assistant", "content": turn.response_text}));
    }
    input.push(json!({"role": "user", "content": prompt_body}));
    json!({
        "model": model_id,
        "input": input,
        "reasoning": {"effort": "none"},
        "max_output_tokens": XAI_MAX_OUTPUT_TOKENS,
        "stream": false,
        "store": false
    })
}

fn parse_responses_api_response(
    value: &Value,
    provider: &str,
    fallback_model_id: &str,
    provider_name: &str,
) -> Result<ProviderResponse, String> {
    let response_text = extract_output_text(value).ok_or_else(|| {
        format!("{provider_name}の応答本文が空でした。送信履歴には保存していません")
    })?;
    let usage = value.get("usage");
    Ok(ProviderResponse {
        provider: provider.to_string(),
        response_id: value
            .get("id")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        model_id: value
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or(fallback_model_id)
            .to_string(),
        response_text,
        finish_reason: value
            .get("status")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        input_tokens: usage
            .and_then(|item| item.get("input_tokens"))
            .and_then(Value::as_i64),
        output_tokens: usage
            .and_then(|item| item.get("output_tokens"))
            .and_then(Value::as_i64),
        reasoning_tokens: usage
            .and_then(|item| item.pointer("/output_tokens_details/reasoning_tokens"))
            .and_then(Value::as_i64),
        total_tokens: usage
            .and_then(|item| item.get("total_tokens"))
            .and_then(Value::as_i64),
    })
}

fn build_openai_request(
    model_id: &str,
    system_prompt: &str,
    prompt_body: &str,
    history: &[ConversationTurn],
) -> Value {
    let mut input = Vec::with_capacity(history.len().saturating_mul(2).saturating_add(1));
    for turn in history {
        input.push(json!({"role": "user", "content": turn.prompt_body}));
        input.push(json!({"role": "assistant", "content": turn.response_text}));
    }
    input.push(json!({"role": "user", "content": prompt_body}));

    let mut request = json!({
        "model": model_id,
        "input": input,
        "reasoning": {"effort": "low"},
        "max_output_tokens": 8192,
        "stream": false,
        "store": false
    });
    if !system_prompt.trim().is_empty() {
        request["instructions"] = Value::String(system_prompt.to_string());
    }
    request
}

async fn send_lm_studio_response(
    model_id: &str,
    system_prompt: &str,
    prompt_body: &str,
    history: &[ConversationTurn],
) -> Result<ProviderResponse, String> {
    let mut messages = Vec::with_capacity(history.len().saturating_mul(2).saturating_add(2));
    if !system_prompt.trim().is_empty() {
        messages.push(json!({"role": "system", "content": system_prompt}));
    }
    for turn in history {
        messages.push(json!({"role": "user", "content": turn.prompt_body}));
        messages.push(json!({"role": "assistant", "content": turn.response_text}));
    }
    messages.push(json!({"role": "user", "content": prompt_body}));
    let request = json!({
        "model": model_id,
        "messages": messages,
        "reasoning_effort": "none",
        "max_tokens": LM_STUDIO_MAX_OUTPUT_TOKENS,
        "stream": false
    });

    let client = http_client(Duration::from_secs(300))?;
    let response = client
        .post(LM_STUDIO_CHAT_URL)
        .json(&request)
        .send()
        .await
        .map_err(|_| "LM Studioへ接続できませんでした。自動再試行はしません".to_string())?;
    let status = response.status();
    let value: Value = response.json().await.map_err(|_| {
        "LM Studioの応答を読み取れませんでした。送信履歴には保存していません".to_string()
    })?;
    if !status.is_success() {
        return Err(provider_error(
            "LM Studioへの送信に失敗しました",
            status,
            &value,
        ));
    }
    parse_lm_studio_response(&value, model_id)
}

fn parse_lm_studio_response(
    value: &Value,
    fallback_model_id: &str,
) -> Result<ProviderResponse, String> {
    parse_chat_completions_response(value, LM_STUDIO_PROVIDER_ID, fallback_model_id, "LM Studio")
}

fn parse_chat_completions_response(
    value: &Value,
    provider: &str,
    fallback_model_id: &str,
    provider_name: &str,
) -> Result<ProviderResponse, String> {
    let response_text = value
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .map(ToString::to_string)
        .ok_or_else(|| {
            format!("{provider_name}の応答本文が空でした。送信履歴には保存していません")
        })?;
    let usage = value.get("usage");
    Ok(ProviderResponse {
        provider: provider.to_string(),
        response_id: value
            .get("id")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        model_id: value
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or(fallback_model_id)
            .to_string(),
        response_text,
        finish_reason: value
            .pointer("/choices/0/finish_reason")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        input_tokens: usage
            .and_then(|item| item.get("prompt_tokens"))
            .and_then(Value::as_i64),
        output_tokens: usage
            .and_then(|item| item.get("completion_tokens"))
            .and_then(Value::as_i64),
        reasoning_tokens: usage
            .and_then(|item| item.pointer("/completion_tokens_details/reasoning_tokens"))
            .and_then(Value::as_i64),
        total_tokens: usage
            .and_then(|item| item.get("total_tokens"))
            .and_then(Value::as_i64),
    })
}

fn http_client(timeout: Duration) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .redirect(Policy::none())
        .timeout(timeout)
        .build()
        .map_err(|_| "Provider通信用の準備ができませんでした".to_string())
}

fn extract_output_text(value: &Value) -> Option<String> {
    if let Some(text) = value.get("output_text").and_then(Value::as_str) {
        if !text.trim().is_empty() {
            return Some(text.to_string());
        }
    }
    let mut parts = Vec::new();
    for output in value.get("output")?.as_array()? {
        let Some(content) = output.get("content").and_then(Value::as_array) else {
            continue;
        };
        for item in content {
            if item.get("type").and_then(Value::as_str) == Some("output_text") {
                if let Some(text) = item.get("text").and_then(Value::as_str) {
                    if !text.trim().is_empty() {
                        parts.push(text);
                    }
                }
            }
        }
    }
    let text = parts.join("\n");
    (!text.trim().is_empty()).then_some(text)
}

fn provider_error(prefix: &str, status: StatusCode, value: &Value) -> String {
    let message = value
        .pointer("/error/message")
        .and_then(Value::as_str)
        .map(|message| message.chars().take(300).collect::<String>());
    match message {
        Some(message) => format!("{prefix}（{}）: {message}", status.as_u16()),
        None => format!("{prefix}（{}）", status.as_u16()),
    }
}

fn provider_error_detail(value: &Value) -> String {
    value
        .pointer("/error/message")
        .and_then(Value::as_str)
        .map(|message| format!("：{}", message.chars().take(300).collect::<String>()))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_text_is_extracted_from_raw_responses_shape() {
        let value = json!({
            "output": [{
                "type": "message",
                "content": [{"type": "output_text", "text": "hello"}]
            }]
        });
        assert_eq!(extract_output_text(&value).as_deref(), Some("hello"));
    }

    #[test]
    fn whitespace_only_responses_text_is_not_success() {
        let top_level = json!({"output_text": "  \n  ", "output": []});
        assert_eq!(extract_output_text(&top_level), None);

        let nested = json!({
            "output": [{
                "content": [{"type": "output_text", "text": "  \n  "}]
            }]
        });
        assert_eq!(extract_output_text(&nested), None);
    }

    #[test]
    fn nested_text_is_used_when_top_level_text_is_blank() {
        let value = json!({
            "output_text": "  ",
            "output": [{
                "content": [{"type": "output_text", "text": "visible"}]
            }]
        });
        assert_eq!(extract_output_text(&value).as_deref(), Some("visible"));
    }

    #[test]
    fn sora_models_are_recognizable_without_classifying_other_models() {
        assert!("sora-2".to_ascii_lowercase().contains("sora"));
        assert!(!OPENAI_MODEL_ID.to_ascii_lowercase().contains("sora"));
    }

    #[test]
    fn only_the_explicit_gpt_5_6_frontier_allowlist_is_sendable() {
        assert_eq!(openai_model_name("gpt-5.6-luna"), Some("GPT-5.6 Luna"));
        assert_eq!(openai_model_name("gpt-5.6-terra"), Some("GPT-5.6 Terra"));
        assert_eq!(openai_model_name("gpt-5.6-sol"), Some("GPT-5.6 Sol"));
        assert_eq!(openai_model_name("gpt-image-2"), None);
        assert_eq!(openai_model_name("text-embedding-3-large"), None);
        assert_eq!(openai_model_name("gpt-5.3-codex"), None);
        assert_eq!(openai_model_name("gpt-5.6-sol-unknown-snapshot"), None);
    }

    #[test]
    fn selected_openai_model_is_preserved_in_the_visible_request() {
        let history = vec![ConversationTurn {
            message_id: "message-1".to_string(),
            thread_turn: 1,
            prompt_body: "earlier prompt".to_string(),
            response_text: "earlier response".to_string(),
        }];
        let request = build_openai_request(
            "gpt-5.6-terra",
            "visible instructions",
            "current prompt",
            &history,
        );
        assert_eq!(
            request.get("model").and_then(Value::as_str),
            Some("gpt-5.6-terra")
        );
        assert_eq!(
            request.pointer("/reasoning/effort").and_then(Value::as_str),
            Some("low")
        );
        assert_eq!(
            request.get("max_output_tokens").and_then(Value::as_u64),
            Some(8192)
        );
        assert_eq!(request.get("store").and_then(Value::as_bool), Some(false));
        assert_eq!(
            request.get("instructions").and_then(Value::as_str),
            Some("visible instructions")
        );
        assert_eq!(
            request.get("input").and_then(Value::as_array).map(Vec::len),
            Some(3)
        );
    }

    #[test]
    fn only_grok_4_3_is_sendable_through_the_initial_xai_adapter() {
        assert_eq!(xai_model_name("grok-4.3"), Some("Grok 4.3"));
        assert_eq!(xai_model_name("grok-4"), None);
        assert_eq!(xai_model_name("grok-imagine-image"), None);
        assert_eq!(xai_model_name("grok-4.3-unknown-snapshot"), None);
    }

    #[test]
    fn only_qwen_3_7_plus_is_sendable_through_the_initial_cloud_adapter() {
        assert_eq!(qwen_model_name(QWEN_MODEL_ID), Some("Qwen 3.7 Plus"));
        assert_eq!(qwen_model_name("qwen3.8-max"), None);
        assert_eq!(qwen_model_name("qwen3.7-plus-unknown-snapshot"), None);
    }

    #[test]
    fn only_gemini_3_6_flash_is_sendable_through_the_initial_adapter() {
        assert_eq!(gemini_model_name(GEMINI_MODEL_ID), Some("Gemini 3.6 Flash"));
        assert_eq!(gemini_model_name("gemini-3.5-flash-lite"), None);
        assert_eq!(gemini_model_name("gemini-3.6-flash-preview"), None);
    }

    #[test]
    fn only_the_pinned_haiku_4_5_snapshot_is_sendable_through_anthropic() {
        assert_eq!(
            anthropic_model_name(ANTHROPIC_MODEL_ID),
            Some("Claude Haiku 4.5")
        );
        assert_eq!(anthropic_model_name("claude-haiku-4-5"), None);
        assert_eq!(anthropic_model_name("claude-sonnet-5"), None);
        assert_eq!(anthropic_model_name("claude-opus-5"), None);
    }

    #[test]
    fn qwen_workspace_id_builds_only_the_fixed_tokyo_endpoint() {
        assert_eq!(
            qwen_endpoint(" ws-example123 ").as_deref(),
            Ok("https://ws-example123.ap-northeast-1.maas.aliyuncs.com/compatible-mode/v1/chat/completions")
        );
        assert!(qwen_endpoint("llm-example123").is_ok());
        assert!(qwen_endpoint("https://evil.example").is_err());
        assert!(qwen_endpoint("llm-example.example").is_err());
        assert!(qwen_endpoint("LLM-UPPERCASE").is_err());
        assert!(qwen_endpoint("sk-ws-secret-example").is_err());
        assert!(qwen_endpoint("workspace-example123").is_err());
        assert!(qwen_endpoint("-invalid").is_err());
        assert!(qwen_endpoint("invalid-").is_err());
    }

    #[test]
    fn cloud_provider_keys_use_separate_allowlisted_keychain_accounts() {
        assert_eq!(
            keychain_account(OPENAI_PROVIDER_ID).as_deref(),
            Ok("openai-api-key")
        );
        assert_eq!(
            keychain_account(XAI_PROVIDER_ID).as_deref(),
            Ok("xai-api-key")
        );
        assert_eq!(
            keychain_account(QWEN_PROVIDER_ID).as_deref(),
            Ok("alibaba-model-studio-api-key")
        );
        assert_eq!(
            keychain_account(GEMINI_PROVIDER_ID).as_deref(),
            Ok("google-gemini-api-key")
        );
        assert_eq!(
            keychain_account(ANTHROPIC_PROVIDER_ID).as_deref(),
            Ok("anthropic-claude-api-key")
        );
        assert!(keychain_account("unknown-provider").is_err());
    }

    #[test]
    fn xai_request_keeps_visible_inputs_and_disables_extra_capabilities() {
        let history = vec![ConversationTurn {
            message_id: "message-1".to_string(),
            thread_turn: 1,
            prompt_body: "earlier prompt".to_string(),
            response_text: "earlier response".to_string(),
        }];
        let request = build_xai_request(
            XAI_MODEL_ID,
            "visible system prompt",
            "current prompt",
            &history,
        );
        assert_eq!(
            request.get("model").and_then(Value::as_str),
            Some(XAI_MODEL_ID)
        );
        assert_eq!(
            request.pointer("/reasoning/effort").and_then(Value::as_str),
            Some("none")
        );
        assert_eq!(
            request.get("max_output_tokens").and_then(Value::as_u64),
            Some(512)
        );
        assert_eq!(request.get("store").and_then(Value::as_bool), Some(false));
        assert!(request.get("tools").is_none());
        let input = request
            .get("input")
            .and_then(Value::as_array)
            .expect("input array");
        assert_eq!(input.len(), 4);
        assert_eq!(input[0].get("role").and_then(Value::as_str), Some("system"));
        assert_eq!(
            input[3].get("content").and_then(Value::as_str),
            Some("current prompt")
        );
    }

    #[test]
    fn xai_response_uses_the_common_token_result() {
        let value = json!({
            "id": "response-xai",
            "model": XAI_MODEL_ID,
            "status": "completed",
            "output_text": "Grok response",
            "usage": {
                "input_tokens": 11,
                "output_tokens": 7,
                "total_tokens": 18,
                "output_tokens_details": {"reasoning_tokens": 0}
            }
        });
        let response = parse_responses_api_response(&value, XAI_PROVIDER_ID, XAI_MODEL_ID, "xAI")
            .expect("parse xAI response");
        assert_eq!(response.provider, XAI_PROVIDER_ID);
        assert_eq!(response.response_text, "Grok response");
        assert_eq!(response.reasoning_tokens, Some(0));
        assert_eq!(response.total_tokens, Some(18));
    }

    #[test]
    fn qwen_request_keeps_visible_inputs_and_disables_thinking_and_tools() {
        let history = vec![ConversationTurn {
            message_id: "message-1".to_string(),
            thread_turn: 1,
            prompt_body: "earlier prompt".to_string(),
            response_text: "earlier response".to_string(),
        }];
        let request = build_qwen_request(
            QWEN_MODEL_ID,
            "visible system prompt",
            "current prompt",
            &history,
        );
        assert_eq!(
            request.get("model").and_then(Value::as_str),
            Some(QWEN_MODEL_ID)
        );
        assert_eq!(
            request.get("enable_thinking").and_then(Value::as_bool),
            Some(false)
        );
        assert_eq!(request.get("max_tokens").and_then(Value::as_u64), Some(512));
        assert_eq!(request.get("stream").and_then(Value::as_bool), Some(false));
        assert!(request.get("tools").is_none());
        let messages = request
            .get("messages")
            .and_then(Value::as_array)
            .expect("messages array");
        assert_eq!(messages.len(), 4);
        assert_eq!(
            messages[0].get("role").and_then(Value::as_str),
            Some("system")
        );
        assert_eq!(
            messages[3].get("content").and_then(Value::as_str),
            Some("current prompt")
        );
    }

    #[test]
    fn qwen_response_uses_the_common_token_result() {
        let value = json!({
            "id": "chatcmpl-qwen",
            "model": QWEN_MODEL_ID,
            "choices": [{
                "message": {"content": "Qwen response"},
                "finish_reason": "stop"
            }],
            "usage": {
                "prompt_tokens": 21,
                "completion_tokens": 8,
                "total_tokens": 29,
                "completion_tokens_details": {"reasoning_tokens": 0}
            }
        });
        let response = parse_chat_completions_response(
            &value,
            QWEN_PROVIDER_ID,
            QWEN_MODEL_ID,
            "Alibaba Cloud Model Studio",
        )
        .expect("parse Qwen response");
        assert_eq!(response.provider, QWEN_PROVIDER_ID);
        assert_eq!(response.response_text, "Qwen response");
        assert_eq!(response.reasoning_tokens, Some(0));
        assert_eq!(response.total_tokens, Some(29));
    }

    #[test]
    fn gemini_request_keeps_visible_inputs_and_uses_minimal_reasoning_without_tools() {
        let history = vec![ConversationTurn {
            message_id: "message-1".to_string(),
            thread_turn: 1,
            prompt_body: "earlier prompt".to_string(),
            response_text: "earlier response".to_string(),
        }];
        let request = build_gemini_request(
            GEMINI_MODEL_ID,
            "visible system prompt",
            "current prompt",
            &history,
        );
        assert_eq!(
            request.get("model").and_then(Value::as_str),
            Some(GEMINI_MODEL_ID)
        );
        assert_eq!(
            request.get("reasoning_effort").and_then(Value::as_str),
            Some("minimal")
        );
        assert_eq!(request.get("max_tokens").and_then(Value::as_u64), Some(512));
        assert_eq!(request.get("stream").and_then(Value::as_bool), Some(false));
        assert!(request.get("tools").is_none());
        let messages = request
            .get("messages")
            .and_then(Value::as_array)
            .expect("messages array");
        assert_eq!(messages.len(), 4);
        assert_eq!(
            messages[0].get("role").and_then(Value::as_str),
            Some("system")
        );
        assert_eq!(
            messages[3].get("content").and_then(Value::as_str),
            Some("current prompt")
        );
    }

    #[test]
    fn gemini_response_uses_the_common_token_result() {
        let value = json!({
            "id": "chatcmpl-gemini",
            "model": GEMINI_MODEL_ID,
            "choices": [{
                "message": {"content": "Gemini response"},
                "finish_reason": "stop"
            }],
            "usage": {
                "prompt_tokens": 31,
                "completion_tokens": 12,
                "total_tokens": 43,
                "completion_tokens_details": {"reasoning_tokens": 2}
            }
        });
        let response = parse_chat_completions_response(
            &value,
            GEMINI_PROVIDER_ID,
            GEMINI_MODEL_ID,
            "Google Gemini",
        )
        .expect("parse Gemini response");
        assert_eq!(response.provider, GEMINI_PROVIDER_ID);
        assert_eq!(response.response_text, "Gemini response");
        assert_eq!(response.reasoning_tokens, Some(2));
        assert_eq!(response.total_tokens, Some(43));
    }

    #[test]
    fn anthropic_request_keeps_visible_inputs_without_optional_paid_features() {
        let history = vec![ConversationTurn {
            message_id: "message-1".to_string(),
            thread_turn: 1,
            prompt_body: "earlier prompt".to_string(),
            response_text: "earlier response".to_string(),
        }];
        let request = build_anthropic_request(
            ANTHROPIC_MODEL_ID,
            "visible system prompt",
            "current prompt",
            &history,
        );
        assert_eq!(
            request.get("model").and_then(Value::as_str),
            Some(ANTHROPIC_MODEL_ID)
        );
        assert_eq!(
            request.get("system").and_then(Value::as_str),
            Some("visible system prompt")
        );
        assert_eq!(
            request.get("max_tokens").and_then(Value::as_u64),
            Some(2048)
        );
        assert_eq!(request.get("stream").and_then(Value::as_bool), Some(false));
        assert!(request.get("thinking").is_none());
        assert!(request.get("tools").is_none());
        assert!(request.get("cache_control").is_none());
        let messages = request
            .get("messages")
            .and_then(Value::as_array)
            .expect("messages array");
        assert_eq!(messages.len(), 3);
        assert_eq!(
            messages[0].get("role").and_then(Value::as_str),
            Some("user")
        );
        assert_eq!(
            messages[2].get("content").and_then(Value::as_str),
            Some("current prompt")
        );
    }

    #[test]
    fn anthropic_response_uses_the_common_token_result() {
        let value = json!({
            "id": "msg-anthropic",
            "model": ANTHROPIC_MODEL_ID,
            "content": [
                {"type": "text", "text": "Claude response"},
                {"type": "text", "text": "second block"}
            ],
            "stop_reason": "end_turn",
            "usage": {
                "input_tokens": 41,
                "output_tokens": 15
            }
        });
        let response =
            parse_anthropic_response(&value, ANTHROPIC_MODEL_ID).expect("parse Anthropic response");
        assert_eq!(response.provider, ANTHROPIC_PROVIDER_ID);
        assert_eq!(response.response_text, "Claude response\nsecond block");
        assert_eq!(response.reasoning_tokens, None);
        assert_eq!(response.total_tokens, Some(56));
        assert_eq!(response.finish_reason.as_deref(), Some("end_turn"));
    }

    #[test]
    fn local_models_include_only_loaded_llms() {
        let response: LmStudioModelsResponse = serde_json::from_value(json!({
            "models": [
                {
                    "type": "llm",
                    "key": "loaded",
                    "display_name": "Loaded Qwen",
                    "quantization": {"name": "Q4_K_M"},
                    "size_bytes": 42,
                    "loaded_instances": [{"id": "qwen-loaded", "config": {"context_length": 8192}}],
                    "capabilities": {"reasoning": {"allowed_options": ["off", "on"]}}
                },
                {
                    "type": "llm",
                    "key": "unloaded",
                    "display_name": "Unloaded Qwen",
                    "quantization": null,
                    "size_bytes": 42,
                    "loaded_instances": [],
                    "capabilities": null
                },
                {
                    "type": "embedding",
                    "key": "embedding",
                    "display_name": "Embedding",
                    "quantization": null,
                    "size_bytes": 42,
                    "loaded_instances": [{"id": "embedding", "config": {"context_length": 2048}}],
                    "capabilities": null
                }
            ]
        }))
        .expect("parse LM Studio models");

        let models = loaded_local_models(response);
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, "qwen-loaded");
        assert_eq!(models[0].reasoning_options, vec!["off", "on"]);
    }

    #[test]
    fn local_response_keeps_reasoning_tokens_separate() {
        let value = json!({
            "id": "chatcmpl-local",
            "model": "qwen3.5-4b",
            "choices": [{
                "message": {"content": "LOCAL response"},
                "finish_reason": "stop"
            }],
            "usage": {
                "prompt_tokens": 20,
                "completion_tokens": 7,
                "total_tokens": 27,
                "completion_tokens_details": {"reasoning_tokens": 2}
            }
        });
        let response = parse_lm_studio_response(&value, "fallback").expect("parse response");
        assert_eq!(response.response_text, "LOCAL response");
        assert_eq!(response.reasoning_tokens, Some(2));
        assert_eq!(response.finish_reason.as_deref(), Some("stop"));
    }

    #[test]
    fn local_response_without_visible_text_is_not_success() {
        let value = json!({
            "choices": [{"message": {"content": "   "}, "finish_reason": "length"}],
            "usage": {"completion_tokens_details": {"reasoning_tokens": 32}}
        });
        assert!(parse_lm_studio_response(&value, "qwen").is_err());
    }
}

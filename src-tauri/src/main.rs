use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::{Cursor, Read, Write},
    path::{Component, Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use image::{ImageFormat, ImageReader, Limits as ImageLimits};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

mod joyo_kanji;
mod provider;
mod safe_fs;
mod storage;

use provider::{ConversationTurn, ModelCacheStatus, ProviderResponse};
use storage::{CanonicalMemo, SaveExchange, ThreadDetail, ThreadSummary};

#[cfg(unix)]
use std::os::unix::fs::MetadataExt as UnixMetadataExt;

const DEFAULT_MAX_FILES: u32 = 100;
const DEFAULT_MAX_TOTAL_MB: u32 = 200;
const BYTES_PER_MB: u64 = 1_000_000;
const DATA_DIRECTORY_NAME: &str = "f-Workbench Data";
const PROJECT_SETTINGS_DIRECTORY: &str = "ProjectSettings";
const PROJECT_SETTINGS_FILE: &str = "project-settings.json";
const SYSTEM_PROMPT_FILE: &str = "system-prompt.md";
const WORKBENCH_SETTINGS_FILE: &str = "workbench-settings.json";
const PROVIDER_CACHE_DIRECTORY: &str = "ProviderCache";
const OPENAI_MODELS_CACHE_FILE: &str = "openai-models.json";
const XAI_MODELS_CACHE_FILE: &str = "xai-models.json";
const GEMINI_MODELS_CACHE_FILE: &str = "gemini-models.json";
const ANTHROPIC_MODELS_CACHE_FILE: &str = "anthropic-models.json";
const DATABASE_FILE: &str = "f-workbench.sqlite3";
const DEFAULT_MODEL_CACHE_DAYS: u32 = 7;
const EDITOR_MAX_FILE_BYTES: usize = 5_000_000;
const ROMAJI_DETECTION_MAX_BYTES: usize = 50_000;
const ROMAJI_WORD_MAX_BYTES: usize = 512;
const ROMAJI_ASSIST_INSTRUCTION: &str = "[Workbench Romaji conversation assist]\nユーザー入力がローマ字で書かれた日本語の場合、その内容を日本語として解釈し、内容に対して日本語で応答してください。\n\n- スペースは単語・文節の区切りの手掛かりです。\n- 半角コンマ `,` は読点、半角ピリオド `.` は句点の手掛かりです。\n- ヘボン式・訓令式・ユーザー独自の多少の表記揺れを許容してください。\n- 助詞や表現が前の語と連結されることがあります。例：`honnzituha` は「本日は」、`sakuratoiu` は「サクラという」です。\n- 固有名詞は原則としてカタカナで表記してください。\n- 漢字は常用漢字の範囲に限定してください。\n- 判断に迷う語を無理に漢字へ変換せず、ひらがなまたはカタカナで表記してください。\n- ユーザーから明示的に求められない限り、入力の日本語訳だけを返さず、入力内容に対して返答してください。\n- 入力を十分に理解できない場合は推測せず、理解できなかったことを日本語で伝え、日本語での再入力を求めてください。";
const ROMAJI_CONVERSION_MAX_CHARS: usize = 5_000;
const ROMAJI_CONVERSION_INSTRUCTION: &str = "[Workbench Romaji to Japanese conversion]\nUser Inputは、英語ではなく、日本語をラテン文字で入力した文章です。内容への返答ではなく、日本語表記への変換だけを行ってください。要約、校正、創作をせず、元の語と意味を保ってください。\n\n- 音が似ていても、別の単語や自然そうな表現へ言い換えないでください。\n- ヘボン式・訓令式・ユーザー独自の多少の表記揺れを許容してください。\n- `nn` は「ん」または後続子音の手掛かり、`tyo` は「ちょ」、`sya` は「しゃ」、`tu` は「つ」の手掛かりです。\n- 助詞や表現が前の語と連結されることがあります。\n- 固有名詞は原則としてカタカナで表記してください。\n- 漢字は常用漢字の範囲に限定してください。\n- 判断に迷う語を無理に漢字へ変換せず、ひらがなまたはカタカナで表記してください。\n- スペースは単語・文節の区切りの手掛かりとして使い、変換後は原則として除去してください。\n- 半角コンマ `,` は読点 `、`、半角ピリオド `.` は句点 `。` の手掛かりです。ピリオドの直後にスペースがなくても、新しい文として解釈してください。\n- 入力の改行を維持してください。\n\n変換例:\n- `honnzitu ha seitenn nari.` → `本日は晴天なり。`\n- `ohayou gozaimasu.kyou no tyousi ha ikaga?` → `おはようございます。今日の調子はいかが？`\n- `sakuratoiu kyara` → `サクラというキャラ`\n\n説明、前置き、Markdown、引用符、コードブロックを加えず、変換後の本文だけを出力してください。";

#[derive(Clone, Deserialize, Serialize)]
struct ScanLimits {
    max_files: u32,
    max_total_mb: u32,
}

impl Default for ScanLimits {
    fn default() -> Self {
        Self {
            max_files: DEFAULT_MAX_FILES,
            max_total_mb: DEFAULT_MAX_TOTAL_MB,
        }
    }
}

impl ScanLimits {
    fn validate(&self) -> Result<(), String> {
        if self.max_files == 0 || self.max_total_mb == 0 {
            return Err("探索上限は1以上にしてください".to_string());
        }
        Ok(())
    }

    fn max_total_bytes(&self) -> u64 {
        u64::from(self.max_total_mb) * BYTES_PER_MB
    }
}

#[derive(Clone, Serialize)]
struct FileEntry {
    relative_path: String,
    file_name: String,
    size_bytes: u64,
    status: MarkdownStatus,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum MarkdownStatus {
    Canonical,
    Noncanonical,
    Unreviewed,
    Rejected,
    #[default]
    Unclassified,
}

#[derive(Clone, Serialize)]
struct ProjectScan {
    root_path: String,
    project_name: String,
    markdown_files: Vec<FileEntry>,
    image_files: Vec<FileEntry>,
    directories: Vec<String>,
    excluded_folders: Vec<String>,
    candidate_count: u32,
    total_size_bytes: u64,
    limit_reached: bool,
    skipped_unreadable_count: u32,
    limits: ScanLimits,
}

#[derive(Serialize)]
struct MarkdownContent {
    relative_path: String,
    content: String,
}

#[derive(Clone, Serialize)]
struct EditorFile {
    relative_path: String,
    file_name: String,
    content: String,
    revision: String,
    size_bytes: u64,
    line_count: usize,
}

#[derive(Serialize)]
struct EditorCreateResult {
    file: EditorFile,
    project: ProjectScan,
}

#[derive(Serialize)]
struct ImagePreview {
    relative_path: String,
    data_url: String,
    source_width: u32,
    source_height: u32,
    preview_width: u32,
    preview_height: u32,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
struct WorkbenchSettings {
    last_project_root: Option<String>,
    scan_limits: ScanLimits,
    model_cache_days: u32,
    alibaba_model_studio_workspace_id: Option<String>,
}

impl Default for WorkbenchSettings {
    fn default() -> Self {
        Self {
            last_project_root: None,
            scan_limits: ScanLimits::default(),
            model_cache_days: DEFAULT_MODEL_CACHE_DAYS,
            alibaba_model_studio_workspace_id: None,
        }
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct ProjectSettings {
    project_id: String,
    root_path: String,
    excluded_folders: Vec<String>,
    classifications: BTreeMap<String, MarkdownStatus>,
}

#[derive(Serialize)]
struct StartupProject {
    limits: ScanLimits,
    project: Option<ProjectScan>,
    notice: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum ContextRole {
    Reference,
    Negative,
}

#[derive(Deserialize)]
#[serde(tag = "source_kind", rename_all = "snake_case")]
enum PromptContextRequest {
    ProjectFile {
        relative_path: String,
        role: ContextRole,
    },
    CanonicalMemo {
        memo_id: String,
        role: ContextRole,
    },
}

#[derive(Deserialize)]
struct PromptCandidateRequest {
    contexts: Vec<PromptContextRequest>,
    user_input: String,
    canonical_declaration: bool,
    thread_id: Option<String>,
    provider: String,
    model_id: String,
    romaji_assist_mode: RomajiAssistMode,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum RomajiAssistMode {
    Auto,
    ForceOn,
    Off,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum ContextSourceKind {
    ProjectFile,
    CanonicalMemo,
}

#[derive(Clone, Deserialize, Serialize)]
struct PreparedContext {
    source_kind: ContextSourceKind,
    source_id: String,
    relative_path: String,
    file_name: String,
    status: MarkdownStatus,
    role: ContextRole,
    content: String,
}

#[derive(Clone, Deserialize, Serialize)]
struct UserInputDiff {
    original: String,
    sent: String,
    has_changes: bool,
}

#[derive(Clone, Deserialize, Serialize)]
struct ProviderTarget {
    provider_id: String,
    provider: String,
    model_id: String,
    model_name: String,
    endpoint_label: String,
    reasoning_label: String,
    max_output_tokens: u32,
    requires_api_key: bool,
}

#[derive(Clone, Deserialize, Serialize)]
struct ConversationHistoryItem {
    turn: usize,
    message_id: String,
    user_prompt: String,
    assistant_response: String,
}

#[derive(Clone, Deserialize, Serialize)]
struct RomajiAssistInfo {
    mode: RomajiAssistMode,
    detected: bool,
    applied: bool,
    instruction: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
struct PromptCandidate {
    system_prompt: String,
    contexts: Vec<PreparedContext>,
    conversation_history: Vec<ConversationHistoryItem>,
    user_input: String,
    canonical_declaration: bool,
    user_input_diff: UserInputDiff,
    prompt_body: String,
    preview_text: String,
    provider_target: ProviderTarget,
    romaji_assist: RomajiAssistInfo,
}

#[derive(Serialize)]
struct PromptDraftResponse {
    token: String,
    candidate: PromptCandidate,
}

#[derive(Clone)]
struct PromptDraft {
    token: String,
    project_id: String,
    project_root: String,
    thread_id: Option<String>,
    candidate: PromptCandidate,
    provider_history: Vec<ConversationTurn>,
    provider_workspace_id: Option<String>,
}

enum PromptDraftState {
    Draft(PromptDraft),
    Approved(PromptDraft),
}

#[derive(Clone)]
struct CompletedExchange {
    recovery_id: String,
    draft: PromptDraft,
    thread_id: String,
    create_thread: bool,
    message_id: String,
    canonical_memo_id: Option<String>,
    created_at_unix: i64,
    contexts_json: String,
    history_message_ids_json: String,
    provider_response: ProviderResponse,
    storage_error: Option<String>,
}

#[derive(Default)]
struct PromptPipelineState {
    draft: Option<PromptDraftState>,
    candidate_build_in_progress: bool,
    in_flight_token: Option<String>,
    pending_exchange: Option<CompletedExchange>,
    recovery_in_progress: bool,
    project_switch_in_progress: bool,
    romaji_conversion_in_progress: bool,
}

#[derive(Serialize)]
struct QwenWorkspaceStatus {
    workspace_id: Option<String>,
    region: &'static str,
    endpoint_preview: Option<String>,
    configured: bool,
}

#[derive(Serialize)]
struct SendResult {
    project_root: String,
    thread: Option<ThreadDetail>,
    provider_response: ProviderResponse,
    snapshot_saved: bool,
    recovery_id: Option<String>,
    storage_error: Option<String>,
}

#[derive(Deserialize)]
struct RomajiConversionRequest {
    source_text: String,
    provider: String,
    model_id: String,
    remote_confirmed: bool,
}

#[derive(Serialize)]
struct JoyoValidation {
    valid: bool,
    unsupported_kanji: Vec<String>,
}

#[derive(Serialize)]
struct RomajiConversionResult {
    candidate_text: String,
    provider_target: ProviderTarget,
    provider_response: ProviderResponse,
    joyo_validation: JoyoValidation,
}

#[derive(Default)]
struct AppState {
    project: Mutex<Option<ProjectSession>>,
    prompt_pipeline: Mutex<PromptPipelineState>,
}

struct ProjectSession {
    root: PathBuf,
    root_identity: ProjectRootIdentity,
    markdown_paths: HashSet<String>,
    image_paths: HashSet<String>,
    scan: ProjectScan,
    settings: Option<ProjectSettings>,
    settings_directory: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ProjectRootIdentity {
    canonical_path: PathBuf,
    #[cfg(unix)]
    device: u64,
    #[cfg(unix)]
    inode: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FileGeneration {
    length: u64,
    modified: Option<SystemTime>,
    #[cfg(unix)]
    device: u64,
    #[cfg(unix)]
    inode: u64,
    #[cfg(unix)]
    modified_seconds: i64,
    #[cfg(unix)]
    modified_nanoseconds: i64,
    #[cfg(unix)]
    changed_seconds: i64,
    #[cfg(unix)]
    changed_nanoseconds: i64,
}

#[tauri::command]
fn load_startup_project(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<StartupProject, String> {
    let data_directory = workbench_data_directory(&app)?;
    let settings = load_workbench_settings(&data_directory)?;
    let Some(root_path) = settings.last_project_root.clone() else {
        return Ok(StartupProject {
            limits: settings.scan_limits,
            project: None,
            notice: None,
        });
    };

    match open_project_session(
        PathBuf::from(root_path),
        settings.scan_limits.clone(),
        &data_directory,
    ) {
        Ok(session) => {
            let response = commit_startup_project(&state, session)?;
            Ok(StartupProject {
                limits: settings.scan_limits,
                project: Some(response),
                notice: None,
            })
        }
        Err(_) => Ok(StartupProject {
            limits: settings.scan_limits,
            project: None,
            notice: Some(
                "前回のProjectを開けませんでした。フォルダを選び直してください。".to_string(),
            ),
        }),
    }
}

#[tauri::command]
fn select_project(
    app: AppHandle,
    state: State<'_, AppState>,
    limits: ScanLimits,
) -> Result<ProjectScan, String> {
    begin_project_switch(&state)?;
    let result = (|| {
        limits.validate()?;
        let data_directory = workbench_data_directory(&app)?;
        load_workbench_settings(&data_directory)?;
        let selected = rfd::FileDialog::new()
            .set_title("f-Workbenchで扱うフォルダを選ぶ")
            .pick_folder()
            .ok_or_else(|| "フォルダの選択を取り消しました".to_string())?;

        let session = open_project_session(selected, limits.clone(), &data_directory)?;
        let response = session.scan.clone();
        let mut workbench_settings = load_workbench_settings(&data_directory)?;
        workbench_settings.last_project_root = Some(response.root_path.clone());
        workbench_settings.scan_limits = limits;
        save_workbench_settings(&data_directory, &workbench_settings)?;
        let mut project = state
            .project
            .lock()
            .map_err(|_| "Projectの状態を更新できませんでした".to_string())?;
        *project = Some(session);
        Ok((response, true))
    })();
    finish_project_switch_result(&state, result)
}

#[tauri::command]
fn rescan_project(
    app: AppHandle,
    state: State<'_, AppState>,
    limits: ScanLimits,
    excluded_folders: Vec<String>,
) -> Result<ProjectScan, String> {
    invalidate_core_prompt_draft(&state)?;
    limits.validate()?;
    let data_directory = workbench_data_directory(&app)?;
    load_workbench_settings(&data_directory)?;
    let project = state
        .project
        .lock()
        .map_err(|_| "Projectの状態を読めませんでした".to_string())?;
    let active = project
        .as_ref()
        .ok_or_else(|| "Projectを先に選択してください".to_string())?;
    ensure_project_root_unchanged(active)?;
    let root = active.root.clone();
    let expected_root_identity = active.root_identity.clone();
    let settings_directory = active
        .settings_directory
        .clone()
        .ok_or_else(|| "Project設定を読み込めませんでした".to_string())?;
    drop(project);

    let mut settings: ProjectSettings = read_json(
        &settings_directory.join(PROJECT_SETTINGS_FILE),
        "Project設定",
    )?;
    validate_project_settings(&settings, &root, &project_id_for_root(&root))?;
    settings.excluded_folders = normalize_exclusions(excluded_folders)?;
    save_project_settings(&settings_directory, &settings)?;
    let session = build_project_session(
        root,
        limits.clone(),
        settings,
        settings_directory,
        Some(&expected_root_identity),
    )?;
    if session.root_identity != expected_root_identity {
        return Err("Projectのルートが再探索中に差し替えられたため停止しました".to_string());
    }
    let response = session.scan.clone();
    let mut workbench_settings = load_workbench_settings(&data_directory)?;
    workbench_settings.last_project_root = Some(response.root_path.clone());
    workbench_settings.scan_limits = limits;
    save_workbench_settings(&data_directory, &workbench_settings)?;
    let mut project = state
        .project
        .lock()
        .map_err(|_| "Projectの状態を更新できませんでした".to_string())?;
    *project = Some(session);
    Ok(response)
}

#[tauri::command]
fn get_system_prompt(state: State<'_, AppState>) -> Result<String, String> {
    let settings_directory = project_settings_directory_from_state(&state)?;
    read_system_prompt(&settings_directory)
}

#[tauri::command]
fn save_system_prompt(state: State<'_, AppState>, content: String) -> Result<(), String> {
    invalidate_core_prompt_draft(&state)?;
    let settings_directory = project_settings_directory_from_state(&state)?;
    safe_fs::atomic_write(
        &settings_directory.join(SYSTEM_PROMPT_FILE),
        content.as_bytes(),
    )
    .map_err(|_| "System Promptを保存できませんでした".to_string())
}

#[tauri::command]
fn reload_project_settings(state: State<'_, AppState>) -> Result<ProjectScan, String> {
    invalidate_core_prompt_draft(&state)?;
    let project = state
        .project
        .lock()
        .map_err(|_| "Projectの状態を読めませんでした".to_string())?;
    let active = project
        .as_ref()
        .ok_or_else(|| "Projectを先に選択してください".to_string())?;
    ensure_project_root_unchanged(active)?;
    let root = active.root.clone();
    let expected_root_identity = active.root_identity.clone();
    let limits = active.scan.limits.clone();
    let settings_directory = active
        .settings_directory
        .clone()
        .ok_or_else(|| "Project設定を読み込めませんでした".to_string())?;
    drop(project);

    let settings: ProjectSettings = read_json(
        &settings_directory.join(PROJECT_SETTINGS_FILE),
        "Project設定",
    )?;
    validate_project_settings(&settings, &root, &project_id_for_root(&root))?;
    let session = build_project_session(
        root,
        limits,
        settings,
        settings_directory,
        Some(&expected_root_identity),
    )?;
    if session.root_identity != expected_root_identity {
        return Err("Projectのルートが設定再読込み中に差し替えられたため停止しました".to_string());
    }
    let response = session.scan.clone();
    let mut project = state
        .project
        .lock()
        .map_err(|_| "Projectの状態を更新できませんでした".to_string())?;
    *project = Some(session);
    Ok(response)
}

#[tauri::command]
fn open_workbench_data_directory(app: AppHandle) -> Result<(), String> {
    let directory = workbench_data_directory(&app)?;
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(directory)
            .spawn()
            .map_err(|_| "データフォルダを開けませんでした".to_string())?;
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = directory;
        Err("データフォルダを開く操作は、MVPではmacOSだけに対応しています".to_string())
    }
}

#[tauri::command]
async fn build_prompt_candidate(
    app: AppHandle,
    state: State<'_, AppState>,
    request: PromptCandidateRequest,
) -> Result<PromptDraftResponse, String> {
    begin_prompt_candidate_build(&state)?;
    let build_result = async {
        let PromptCandidateRequest {
            contexts: context_requests,
            user_input,
            canonical_declaration,
            thread_id,
            provider: provider_id,
            model_id,
            romaji_assist_mode,
        } = request;
        let data_directory = workbench_data_directory(&app)?;
        let database_path = data_directory.join(DATABASE_FILE);
        storage::initialize(&database_path)?;
        let (system_prompt, contexts, project_id, project_root) = {
            let project = state
                .project
                .lock()
                .map_err(|_| "Projectの状態を読めませんでした".to_string())?;
            let session = project
                .as_ref()
                .ok_or_else(|| "Projectを先に選択してください".to_string())?;
            let system_prompt = read_system_prompt(
                session
                    .settings_directory
                    .as_deref()
                    .ok_or_else(|| "Project設定を読み込めませんでした".to_string())?,
            )?;
            let settings = session
                .settings
                .as_ref()
                .ok_or_else(|| "Project設定を読み込めませんでした".to_string())?;
            let contexts = prepare_contexts(
                session,
                &database_path,
                &settings.project_id,
                context_requests,
            )?;
            (
                system_prompt,
                contexts,
                settings.project_id.clone(),
                session.root.to_string_lossy().to_string(),
            )
        };

        let provider_history =
            storage::conversation_history(&database_path, &project_id, thread_id.as_deref())?;
        let workbench_settings = load_workbench_settings(&data_directory)?;
        let provider_workspace_id = if provider_id == provider::QWEN_PROVIDER_ID {
            workbench_settings.alibaba_model_studio_workspace_id.clone()
        } else {
            None
        };
        let validated_target =
            provider::validate_target(&provider_id, &model_id, provider_workspace_id.as_deref())
                .await?;
        let provider_target = ProviderTarget {
            provider_id: validated_target.provider,
            provider: validated_target.provider_name,
            model_id: validated_target.model_id,
            model_name: validated_target.model_name,
            endpoint_label: validated_target.endpoint_label,
            reasoning_label: validated_target.reasoning_label,
            max_output_tokens: validated_target.max_output_tokens,
            requires_api_key: validated_target.requires_api_key,
        };
        let candidate = build_prompt_candidate_from_parts(
            system_prompt,
            contexts,
            user_input,
            canonical_declaration,
            &provider_history,
            provider_target,
            romaji_assist_mode,
        );
        let token = new_runtime_id("prompt")?;
        let draft = PromptDraft {
            token: token.clone(),
            project_id,
            project_root,
            thread_id,
            candidate: candidate.clone(),
            provider_history,
            provider_workspace_id,
        };
        Ok::<_, String>((draft, PromptDraftResponse { token, candidate }))
    }
    .await;
    match build_result {
        Ok((draft, response)) => {
            finish_prompt_candidate_build(&state, Some(draft))?;
            Ok(response)
        }
        Err(error) => {
            finish_prompt_candidate_build(&state, None)?;
            Err(error)
        }
    }
}

#[tauri::command]
fn approve_prompt_candidate(state: State<'_, AppState>, token: String) -> Result<(), String> {
    let mut pipeline = state
        .prompt_pipeline
        .lock()
        .map_err(|_| "送信候補の状態を更新できませんでした".to_string())?;
    ensure_pipeline_idle_for_new_candidate(&pipeline)?;
    let current = pipeline
        .draft
        .take()
        .ok_or_else(|| "送信候補が変わりました。もう一度組み立ててください".to_string())?;
    match current {
        PromptDraftState::Draft(draft) if draft.token == token => {
            pipeline.draft = Some(PromptDraftState::Approved(draft));
            Ok(())
        }
        other => {
            pipeline.draft = Some(other);
            Err("送信候補が変わりました。もう一度組み立ててください".to_string())
        }
    }
}

fn begin_prompt_candidate_build(state: &State<'_, AppState>) -> Result<(), String> {
    let mut pipeline = state
        .prompt_pipeline
        .lock()
        .map_err(|_| "送信候補の状態を確認できませんでした".to_string())?;
    reserve_prompt_candidate_build(&mut pipeline)
}

fn finish_prompt_candidate_build(
    state: &State<'_, AppState>,
    draft: Option<PromptDraft>,
) -> Result<(), String> {
    let mut pipeline = state
        .prompt_pipeline
        .lock()
        .map_err(|_| "送信候補の状態を更新できませんでした".to_string())?;
    complete_prompt_candidate_build(&mut pipeline, draft)
}

fn reserve_prompt_candidate_build(pipeline: &mut PromptPipelineState) -> Result<(), String> {
    ensure_pipeline_idle_for_new_candidate(pipeline)?;
    pipeline.candidate_build_in_progress = true;
    Ok(())
}

fn complete_prompt_candidate_build(
    pipeline: &mut PromptPipelineState,
    draft: Option<PromptDraft>,
) -> Result<(), String> {
    if !pipeline.candidate_build_in_progress {
        return Err("送信候補の組立状態が失われたため結果を採用しませんでした".to_string());
    }
    pipeline.candidate_build_in_progress = false;
    if let Some(draft) = draft {
        pipeline.draft = Some(PromptDraftState::Draft(draft));
    }
    Ok(())
}

fn ensure_pipeline_idle_for_new_candidate(pipeline: &PromptPipelineState) -> Result<(), String> {
    if pipeline.candidate_build_in_progress {
        return Err("送信候補の組立が終わるまで別の送信操作を開始できません".to_string());
    }
    if pipeline.project_switch_in_progress {
        return Err("Projectの切替が終わるまで送信操作を開始できません".to_string());
    }
    if pipeline.romaji_conversion_in_progress {
        return Err("ローマ字変換の応答を待っている間は送信操作を開始できません".to_string());
    }
    if pipeline.in_flight_token.is_some() {
        return Err("AIの応答を待っている間は、新しい送信候補を作れません".to_string());
    }
    if pipeline.pending_exchange.is_some() {
        return Err(
            "AI応答のSnapshotが未保存です。保存だけ再試行するか、明示的に破棄してください"
                .to_string(),
        );
    }
    if pipeline.recovery_in_progress {
        return Err("Snapshot保存の再試行が終わるまでお待ちください".to_string());
    }
    Ok(())
}

fn pipeline_exit_block_reason(pipeline: &PromptPipelineState) -> Option<&'static str> {
    if pipeline.pending_exchange.is_some() {
        Some("pending_exchange")
    } else if pipeline.recovery_in_progress {
        Some("snapshot_recovery")
    } else if pipeline.in_flight_token.is_some() {
        Some("provider_request")
    } else if pipeline.romaji_conversion_in_progress {
        Some("romaji_conversion")
    } else if pipeline.candidate_build_in_progress {
        Some("candidate_build")
    } else if pipeline.project_switch_in_progress {
        Some("project_switch")
    } else {
        None
    }
}

#[tauri::command]
fn get_exit_block_reason(state: State<'_, AppState>) -> Result<Option<String>, String> {
    let pipeline = state
        .prompt_pipeline
        .lock()
        .map_err(|_| "終了前の安全確認を行えませんでした".to_string())?;
    Ok(pipeline_exit_block_reason(&pipeline).map(str::to_string))
}

fn begin_project_switch(state: &State<'_, AppState>) -> Result<(), String> {
    let mut pipeline = state
        .prompt_pipeline
        .lock()
        .map_err(|_| "送信状態を確認できませんでした".to_string())?;
    reserve_project_switch(&mut pipeline)
}

fn commit_startup_project(
    state: &State<'_, AppState>,
    session: ProjectSession,
) -> Result<ProjectScan, String> {
    // StrictMode can request startup restoration twice in development. Preparing
    // the same Session concurrently is harmless; only the final state swap must
    // be atomic against Prompt dispatch and an interactive Project switch.
    let mut pipeline = state
        .prompt_pipeline
        .lock()
        .map_err(|_| "送信状態を確認できませんでした".to_string())?;
    let mut project = state
        .project
        .lock()
        .map_err(|_| "Projectの状態を更新できませんでした".to_string())?;
    if pipeline.pending_exchange.is_some()
        && project
            .as_ref()
            .is_some_and(|active| active.root_identity == session.root_identity)
    {
        // A WebView reload keeps Rust state alive. Keep the existing Project and
        // Pending exchange so the new UI can hydrate the save-only recovery.
        return project
            .as_ref()
            .map(|active| active.scan.clone())
            .ok_or_else(|| "既存Projectの状態を復元できませんでした".to_string());
    }
    ensure_pipeline_idle_for_new_candidate(&pipeline)?;
    let response = session.scan.clone();
    *project = Some(session);
    pipeline.draft = None;
    Ok(response)
}

fn finish_project_switch_result<T>(
    state: &State<'_, AppState>,
    result: Result<(T, bool), String>,
) -> Result<T, String> {
    let mut pipeline = state
        .prompt_pipeline
        .lock()
        .map_err(|_| "Project切替の状態を確定できませんでした".to_string())?;
    match result {
        Ok((value, switched)) => {
            complete_project_switch(&mut pipeline, switched)?;
            Ok(value)
        }
        Err(error) => {
            complete_project_switch(&mut pipeline, false)?;
            Err(error)
        }
    }
}

fn reserve_project_switch(pipeline: &mut PromptPipelineState) -> Result<(), String> {
    ensure_pipeline_idle_for_new_candidate(pipeline)
        .map_err(|error| format!("{error}\n現在の処理を終えてからProjectを切り替えてください"))?;
    pipeline.project_switch_in_progress = true;
    Ok(())
}

fn complete_project_switch(
    pipeline: &mut PromptPipelineState,
    switched: bool,
) -> Result<(), String> {
    if !pipeline.project_switch_in_progress {
        return Err("Project切替の予約状態が失われたため停止しました".to_string());
    }
    pipeline.project_switch_in_progress = false;
    if switched {
        pipeline.draft = None;
    }
    Ok(())
}

fn reserve_romaji_conversion(pipeline: &mut PromptPipelineState) -> Result<(), String> {
    ensure_pipeline_idle_for_new_candidate(pipeline)?;
    pipeline.romaji_conversion_in_progress = true;
    Ok(())
}

fn complete_romaji_conversion(pipeline: &mut PromptPipelineState) -> Result<(), String> {
    if !pipeline.romaji_conversion_in_progress {
        return Err("ローマ字変換の実行状態が失われたため停止しました".to_string());
    }
    pipeline.romaji_conversion_in_progress = false;
    Ok(())
}

fn begin_romaji_conversion(state: &State<'_, AppState>) -> Result<(), String> {
    let mut pipeline = state
        .prompt_pipeline
        .lock()
        .map_err(|_| "ローマ字変換の状態を更新できませんでした".to_string())?;
    reserve_romaji_conversion(&mut pipeline)
}

fn finish_romaji_conversion(state: &State<'_, AppState>) -> Result<(), String> {
    let mut pipeline = state
        .prompt_pipeline
        .lock()
        .map_err(|_| "ローマ字変換の状態を更新できませんでした".to_string())?;
    complete_romaji_conversion(&mut pipeline)
}

fn approved_prompt_snapshot(
    state: &State<'_, AppState>,
    token: &str,
) -> Result<PromptDraft, String> {
    let pipeline = state
        .prompt_pipeline
        .lock()
        .map_err(|_| "送信候補の状態を読めませんでした".to_string())?;
    ensure_pipeline_idle_for_new_candidate(&pipeline)?;
    match pipeline.draft.as_ref() {
        Some(PromptDraftState::Approved(draft)) if draft.token == token => Ok(draft.clone()),
        _ => Err("承認済みの送信候補がありません".to_string()),
    }
}

fn begin_prompt_send(state: &State<'_, AppState>, token: &str) -> Result<PromptDraft, String> {
    let mut pipeline = state
        .prompt_pipeline
        .lock()
        .map_err(|_| "送信候補の状態を更新できませんでした".to_string())?;
    consume_approved_prompt(&mut pipeline, token)
}

fn consume_approved_prompt(
    pipeline: &mut PromptPipelineState,
    token: &str,
) -> Result<PromptDraft, String> {
    ensure_pipeline_idle_for_new_candidate(pipeline)?;
    let current = pipeline
        .draft
        .take()
        .ok_or_else(|| "承認済みの送信候補がありません".to_string())?;
    match current {
        PromptDraftState::Approved(draft) if draft.token == token => {
            pipeline.in_flight_token = Some(token.to_string());
            Ok(draft)
        }
        other => {
            pipeline.draft = Some(other);
            Err("承認済みの送信候補がありません".to_string())
        }
    }
}

fn finish_prompt_send(state: &State<'_, AppState>, token: &str) -> Result<(), String> {
    let mut pipeline = state
        .prompt_pipeline
        .lock()
        .map_err(|_| "送信状態を更新できませんでした".to_string())?;
    if pipeline.in_flight_token.as_deref() != Some(token) {
        return Err("送信状態が変わったため結果を確定できませんでした".to_string());
    }
    pipeline.in_flight_token = None;
    Ok(())
}

fn store_pending_exchange(
    state: &State<'_, AppState>,
    token: &str,
    completed: CompletedExchange,
) -> Result<(), String> {
    let mut pipeline = state
        .prompt_pipeline
        .lock()
        .map_err(|_| "未保存応答の状態を更新できませんでした".to_string())?;
    store_pending_exchange_in_pipeline(&mut pipeline, token, completed)
}

fn store_pending_exchange_in_pipeline(
    pipeline: &mut PromptPipelineState,
    token: &str,
    completed: CompletedExchange,
) -> Result<(), String> {
    if pipeline.in_flight_token.as_deref() != Some(token) {
        return Err("送信状態が変わったため未保存応答を保持できませんでした".to_string());
    }
    if pipeline.pending_exchange.is_some() {
        return Err("別の未保存応答が残っているため結果を保持できませんでした".to_string());
    }
    pipeline.in_flight_token = None;
    pipeline.pending_exchange = Some(completed);
    Ok(())
}

fn begin_pending_exchange_recovery(
    state: &State<'_, AppState>,
    recovery_id: &str,
) -> Result<CompletedExchange, String> {
    let mut pipeline = state
        .prompt_pipeline
        .lock()
        .map_err(|_| "未保存応答の状態を確認できませんでした".to_string())?;
    begin_pending_exchange_recovery_in_pipeline(&mut pipeline, recovery_id)
}

fn begin_pending_exchange_recovery_in_pipeline(
    pipeline: &mut PromptPipelineState,
    recovery_id: &str,
) -> Result<CompletedExchange, String> {
    if pipeline.in_flight_token.is_some() {
        return Err("AIの応答を待っている間はSnapshot保存を再試行できません".to_string());
    }
    if pipeline.recovery_in_progress {
        return Err("Snapshot保存はすでに再試行中です".to_string());
    }
    let pending = pipeline
        .pending_exchange
        .as_ref()
        .filter(|pending| pending.recovery_id == recovery_id)
        .cloned()
        .ok_or_else(|| "保存を再試行できる未保存応答が見つかりません".to_string())?;
    pipeline.recovery_in_progress = true;
    Ok(pending)
}

fn finish_pending_exchange_recovery(
    state: &State<'_, AppState>,
    recovery_id: &str,
    saved: bool,
    storage_error: Option<&str>,
) -> Result<(), String> {
    let mut pipeline = state
        .prompt_pipeline
        .lock()
        .map_err(|_| "未保存応答の状態を更新できませんでした".to_string())?;
    finish_pending_exchange_recovery_in_pipeline(&mut pipeline, recovery_id, saved, storage_error)
}

fn finish_pending_exchange_recovery_in_pipeline(
    pipeline: &mut PromptPipelineState,
    recovery_id: &str,
    saved: bool,
    storage_error: Option<&str>,
) -> Result<(), String> {
    if !pipeline.recovery_in_progress {
        return Err("Snapshot保存の再試行状態を確認できませんでした".to_string());
    }
    if saved {
        let matches = pipeline
            .pending_exchange
            .as_ref()
            .is_some_and(|pending| pending.recovery_id == recovery_id);
        if !matches {
            return Err("保存済み応答の状態が変わっています".to_string());
        }
        pipeline.pending_exchange = None;
    } else if let (Some(pending), Some(error)) = (pipeline.pending_exchange.as_mut(), storage_error)
    {
        if pending.recovery_id == recovery_id {
            pending.storage_error = Some(error.to_string());
        }
    }
    pipeline.recovery_in_progress = false;
    Ok(())
}

fn discard_pending_exchange_in_pipeline(
    pipeline: &mut PromptPipelineState,
    recovery_id: &str,
) -> Result<(), String> {
    if pipeline.recovery_in_progress {
        return Err("Snapshot保存の再試行が終わるまで破棄できません".to_string());
    }
    let matches = pipeline
        .pending_exchange
        .as_ref()
        .is_some_and(|pending| pending.recovery_id == recovery_id);
    if !matches {
        return Err("破棄できる未保存応答が見つかりません".to_string());
    }
    pipeline.pending_exchange = None;
    Ok(())
}

fn save_completed_exchange(
    database_path: &Path,
    completed: &CompletedExchange,
) -> Result<ThreadDetail, String> {
    let draft = &completed.draft;
    let response = &completed.provider_response;
    storage::save_exchange(
        database_path,
        SaveExchange {
            project_id: &draft.project_id,
            project_root: &draft.project_root,
            thread_id: &completed.thread_id,
            create_thread: completed.create_thread,
            message_id: &completed.message_id,
            canonical_memo_id: completed.canonical_memo_id.as_deref(),
            created_at_unix: completed.created_at_unix,
            original_user_input: &draft.candidate.user_input_diff.original,
            sent_user_input: &draft.candidate.user_input_diff.sent,
            canonical_declaration: draft.candidate.canonical_declaration,
            system_prompt: &draft.candidate.system_prompt,
            prompt_body: &draft.candidate.prompt_body,
            final_prompt_preview: &draft.candidate.preview_text,
            contexts_json: &completed.contexts_json,
            history_message_ids_json: &completed.history_message_ids_json,
            provider: &draft.candidate.provider_target.provider,
            model_id: &draft.candidate.provider_target.model_id,
            provider_response_id: response.response_id.as_deref().unwrap_or(""),
            response_text: &response.response_text,
            finish_reason: response.finish_reason.as_deref(),
            input_tokens: response.input_tokens,
            output_tokens: response.output_tokens,
            reasoning_tokens: response.reasoning_tokens,
            total_tokens: response.total_tokens,
        },
    )
}

fn send_result_for_saved_exchange(
    completed: &CompletedExchange,
    thread: ThreadDetail,
) -> SendResult {
    SendResult {
        project_root: completed.draft.project_root.clone(),
        thread: Some(thread),
        provider_response: completed.provider_response.clone(),
        snapshot_saved: true,
        recovery_id: None,
        storage_error: None,
    }
}

#[tauri::command]
async fn send_approved_prompt(
    app: AppHandle,
    state: State<'_, AppState>,
    token: String,
) -> Result<SendResult, String> {
    let draft = approved_prompt_snapshot(&state, &token)?;
    let active_project_id = active_project_id(&state)?;
    if active_project_id != draft.project_id {
        return Err("Projectが変わったため送信できません。もう一度確認してください".to_string());
    }
    let data_directory = workbench_data_directory(&app)?;
    let database_path = data_directory.join(DATABASE_FILE);
    storage::initialize(&database_path)?;
    let current_history = storage::conversation_history(
        &database_path,
        &draft.project_id,
        draft.thread_id.as_deref(),
    )?;
    if current_history != draft.provider_history {
        return Err(
            "Threadの参照設定が変わったため送信できません。もう一度組み立てて確認してください"
                .to_string(),
        );
    }
    if draft.candidate.provider_target.provider_id == provider::QWEN_PROVIDER_ID {
        let current_workspace_id = load_workbench_settings(&data_directory)?
            .alibaba_model_studio_workspace_id
            .map(|value| provider::normalize_qwen_workspace_id(&value))
            .transpose()?;
        if current_workspace_id != draft.provider_workspace_id {
            return Err("Alibaba Cloud Workspace IDが変わったため送信できません。もう一度組み立てて確認してください".to_string());
        }
    }

    let contexts_json = serde_json::to_string(&draft.candidate.contexts)
        .map_err(|_| "Context Snapshotを保存する内容を作れませんでした".to_string())?;
    let history_message_ids_json = serde_json::to_string(
        &draft
            .provider_history
            .iter()
            .map(|turn| turn.message_id.as_str())
            .collect::<Vec<_>>(),
    )
    .map_err(|_| "会話履歴Snapshotを保存する内容を作れませんでした".to_string())?;
    let create_thread = draft.thread_id.is_none();
    let thread_id = draft.thread_id.clone().unwrap_or(new_runtime_id("thread")?);
    let message_id = new_runtime_id("message")?;
    let canonical_memo_id = draft
        .candidate
        .canonical_declaration
        .then(|| new_runtime_id("canonical"))
        .transpose()?;
    let created_at_unix = unix_now()?;

    let draft = begin_prompt_send(&state, &token)?;

    let provider_response = match provider::send_response(
        &draft.candidate.provider_target.provider_id,
        &draft.candidate.provider_target.model_id,
        &draft.candidate.system_prompt,
        &draft.candidate.prompt_body,
        &draft.provider_history,
        draft.provider_workspace_id.as_deref(),
    )
    .await
    {
        Ok(response) => response,
        Err(error) => {
            finish_prompt_send(&state, &token)?;
            return Err(format!(
                "{error}\n送信先で処理済みの可能性があるため、承認は一度だけ消費しました。再送する場合は送信候補をもう一度確認・承認してください"
            ));
        }
    };

    let completed = CompletedExchange {
        recovery_id: message_id.clone(),
        draft,
        thread_id,
        create_thread,
        message_id,
        canonical_memo_id,
        created_at_unix,
        contexts_json,
        history_message_ids_json,
        provider_response,
        storage_error: None,
    };
    match save_completed_exchange(&database_path, &completed) {
        Ok(thread) => {
            finish_prompt_send(&state, &token)?;
            Ok(send_result_for_saved_exchange(&completed, thread))
        }
        Err(storage_error) => {
            let mut completed = completed;
            completed.storage_error = Some(storage_error.clone());
            store_pending_exchange(&state, &token, completed.clone())?;
            Ok(SendResult {
                project_root: completed.draft.project_root.clone(),
                thread: None,
                provider_response: completed.provider_response,
                snapshot_saved: false,
                recovery_id: Some(completed.recovery_id),
                storage_error: completed.storage_error,
            })
        }
    }
}

#[tauri::command]
fn get_pending_exchange(state: State<'_, AppState>) -> Result<Option<SendResult>, String> {
    let pipeline = state
        .prompt_pipeline
        .lock()
        .map_err(|_| "未保存応答の状態を確認できませんでした".to_string())?;
    Ok(pipeline
        .pending_exchange
        .as_ref()
        .map(|pending| SendResult {
            project_root: pending.draft.project_root.clone(),
            thread: None,
            provider_response: pending.provider_response.clone(),
            snapshot_saved: false,
            recovery_id: Some(pending.recovery_id.clone()),
            storage_error: pending.storage_error.clone(),
        }))
}

#[tauri::command]
fn retry_pending_exchange_save(
    app: AppHandle,
    state: State<'_, AppState>,
    recovery_id: String,
) -> Result<SendResult, String> {
    let pending = begin_pending_exchange_recovery(&state, &recovery_id)?;
    let save_result = (|| {
        let database_path = workbench_data_directory(&app)?.join(DATABASE_FILE);
        storage::initialize(&database_path)?;
        save_completed_exchange(&database_path, &pending)
    })();
    match save_result {
        Ok(thread) => {
            finish_pending_exchange_recovery(&state, &recovery_id, true, None)?;
            Ok(send_result_for_saved_exchange(&pending, thread))
        }
        Err(error) => {
            finish_pending_exchange_recovery(&state, &recovery_id, false, Some(&error))?;
            Err(format!(
                "{error}\nAIへは再送していません。保存先を確認してから、Snapshot保存だけをもう一度試してください"
            ))
        }
    }
}

#[tauri::command]
fn discard_pending_exchange(state: State<'_, AppState>, recovery_id: String) -> Result<(), String> {
    let mut pipeline = state
        .prompt_pipeline
        .lock()
        .map_err(|_| "未保存応答の状態を更新できませんでした".to_string())?;
    discard_pending_exchange_in_pipeline(&mut pipeline, &recovery_id)
}

#[tauri::command]
async fn convert_romaji_selection(
    app: AppHandle,
    state: State<'_, AppState>,
    request: RomajiConversionRequest,
) -> Result<RomajiConversionResult, String> {
    let source_text = request.source_text;
    validate_romaji_conversion_source(&source_text)?;
    if request.provider != provider::LM_STUDIO_PROVIDER_ID && !request.remote_confirmed {
        return Err("REMOTE変換は料金案内を確認した明示操作の後だけ開始できます".to_string());
    }
    begin_romaji_conversion(&state)?;
    let conversion_result = async {
        let _active_project = active_project_id(&state)?;
        let data_directory = workbench_data_directory(&app)?;
        let provider_workspace_id = if request.provider == provider::QWEN_PROVIDER_ID {
            load_workbench_settings(&data_directory)?
                .alibaba_model_studio_workspace_id
                .map(|value| provider::normalize_qwen_workspace_id(&value))
                .transpose()?
        } else {
            None
        };
        let validated_target = provider::validate_target(
            &request.provider,
            &request.model_id,
            provider_workspace_id.as_deref(),
        )
        .await?;
        let provider_target = ProviderTarget {
            provider_id: validated_target.provider,
            provider: validated_target.provider_name,
            model_id: validated_target.model_id,
            model_name: validated_target.model_name,
            endpoint_label: validated_target.endpoint_label,
            reasoning_label: validated_target.reasoning_label,
            max_output_tokens: validated_target.max_output_tokens,
            requires_api_key: validated_target.requires_api_key,
        };
        let provider_response = provider::send_response(
            &provider_target.provider_id,
            &provider_target.model_id,
            ROMAJI_CONVERSION_INSTRUCTION,
            &source_text,
            &[],
            provider_workspace_id.as_deref(),
        )
        .await?;
        if provider_response.response_text.trim().is_empty() {
            return Err("変換Providerから空の候補が返りました。本文は変更していません".to_string());
        }
        let candidate_text = provider_response.response_text.clone();
        let joyo_validation = validate_joyo_text(&candidate_text);
        Ok(RomajiConversionResult {
            candidate_text,
            provider_target,
            provider_response,
            joyo_validation,
        })
    }
    .await;
    let finish_result = finish_romaji_conversion(&state);
    match (conversion_result, finish_result) {
        (Ok(result), Ok(())) => Ok(result),
        (Err(error), Ok(())) => Err(error),
        (_, Err(error)) => Err(error),
    }
}

#[tauri::command]
fn validate_joyo_kanji(text: String) -> Result<JoyoValidation, String> {
    if text.len() > EDITOR_MAX_FILE_BYTES {
        return Err("変換候補が5MBを超えるため常用漢字検査を行いませんでした".to_string());
    }
    Ok(validate_joyo_text(&text))
}

fn validate_romaji_conversion_source(source_text: &str) -> Result<(), String> {
    if source_text.trim().is_empty() {
        return Err("ローマ字→日本語変換には、空でない選択範囲が必要です".to_string());
    }
    if source_text.chars().count() > ROMAJI_CONVERSION_MAX_CHARS {
        return Err(format!(
            "ローマ字→日本語変換は一回{}文字までです。選択範囲を小さくしてください",
            ROMAJI_CONVERSION_MAX_CHARS
        ));
    }
    Ok(())
}

fn validate_joyo_text(text: &str) -> JoyoValidation {
    let unsupported_kanji = joyo_kanji::unsupported_kanji(text)
        .into_iter()
        .map(|character| character.to_string())
        .collect::<Vec<_>>();
    JoyoValidation {
        valid: unsupported_kanji.is_empty(),
        unsupported_kanji,
    }
}

#[tauri::command]
fn get_provider_api_key_status(provider_id: String) -> Result<bool, String> {
    provider::api_key_is_saved(&provider_id)
}

#[tauri::command]
fn save_provider_api_key(
    state: State<'_, AppState>,
    provider_id: String,
    api_key: String,
) -> Result<(), String> {
    invalidate_core_prompt_draft(&state)?;
    provider::save_api_key(&provider_id, api_key)
}

#[tauri::command]
fn delete_provider_api_key(state: State<'_, AppState>, provider_id: String) -> Result<(), String> {
    invalidate_core_prompt_draft(&state)?;
    provider::delete_api_key(&provider_id)
}

fn qwen_workspace_status(settings: &WorkbenchSettings) -> Result<QwenWorkspaceStatus, String> {
    let workspace_id = settings
        .alibaba_model_studio_workspace_id
        .as_deref()
        .map(provider::normalize_qwen_workspace_id)
        .transpose()?;
    let endpoint_preview = workspace_id
        .as_deref()
        .map(provider::qwen_endpoint)
        .transpose()?;
    Ok(QwenWorkspaceStatus {
        configured: workspace_id.is_some(),
        workspace_id,
        region: "Japan (Tokyo)",
        endpoint_preview,
    })
}

#[tauri::command]
fn get_qwen_workspace_settings(app: AppHandle) -> Result<QwenWorkspaceStatus, String> {
    let data_directory = workbench_data_directory(&app)?;
    qwen_workspace_status(&load_workbench_settings(&data_directory)?)
}

#[tauri::command]
fn save_qwen_workspace_id(
    app: AppHandle,
    state: State<'_, AppState>,
    workspace_id: String,
) -> Result<QwenWorkspaceStatus, String> {
    invalidate_core_prompt_draft(&state)?;
    let data_directory = workbench_data_directory(&app)?;
    let mut settings = load_workbench_settings(&data_directory)?;
    settings.alibaba_model_studio_workspace_id =
        Some(provider::normalize_qwen_workspace_id(&workspace_id)?);
    save_workbench_settings(&data_directory, &settings)?;
    qwen_workspace_status(&settings)
}

#[tauri::command]
async fn get_local_provider_status() -> Result<provider::LocalProviderStatus, String> {
    provider::local_provider_status().await
}

#[tauri::command]
fn get_provider_model_cache(
    app: AppHandle,
    provider_id: String,
) -> Result<ModelCacheStatus, String> {
    let data_directory = workbench_data_directory(&app)?;
    let settings = load_workbench_settings(&data_directory)?;
    provider::load_model_cache(
        &model_cache_path(&data_directory, &provider_id)?,
        &provider_id,
        settings.model_cache_days,
        unix_now()?,
    )
}

#[tauri::command]
async fn refresh_provider_models(
    app: AppHandle,
    provider_id: String,
) -> Result<ModelCacheStatus, String> {
    let data_directory = workbench_data_directory(&app)?;
    let settings = load_workbench_settings(&data_directory)?;
    let now = unix_now()?;
    let path = model_cache_path(&data_directory, &provider_id)?;
    provider::refresh_model_cache(&path, &provider_id, now).await?;
    provider::load_model_cache(&path, &provider_id, settings.model_cache_days, now)
}

#[tauri::command]
fn set_model_cache_days(
    app: AppHandle,
    provider_id: String,
    days: u32,
) -> Result<ModelCacheStatus, String> {
    if days == 0 {
        return Err("モデル一覧キャッシュの日数は1以上にしてください".to_string());
    }
    let data_directory = workbench_data_directory(&app)?;
    let mut settings = load_workbench_settings(&data_directory)?;
    settings.model_cache_days = days;
    save_workbench_settings(&data_directory, &settings)?;
    provider::load_model_cache(
        &model_cache_path(&data_directory, &provider_id)?,
        &provider_id,
        days,
        unix_now()?,
    )
}

#[tauri::command]
fn list_threads(app: AppHandle, state: State<'_, AppState>) -> Result<Vec<ThreadSummary>, String> {
    let project_id = active_project_id(&state)?;
    let database_path = workbench_data_directory(&app)?.join(DATABASE_FILE);
    storage::initialize(&database_path)?;
    storage::list_threads(&database_path, &project_id)
}

#[tauri::command]
fn search_threads(
    app: AppHandle,
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<ThreadSummary>, String> {
    let project_id = active_project_id(&state)?;
    let database_path = workbench_data_directory(&app)?.join(DATABASE_FILE);
    storage::initialize(&database_path)?;
    storage::search_threads(&database_path, &project_id, &query)
}

#[tauri::command]
fn get_thread(
    app: AppHandle,
    state: State<'_, AppState>,
    thread_id: String,
) -> Result<ThreadDetail, String> {
    let project_id = active_project_id(&state)?;
    let database_path = workbench_data_directory(&app)?.join(DATABASE_FILE);
    storage::initialize(&database_path)?;
    storage::get_thread(&database_path, &project_id, &thread_id)
}

#[tauri::command]
fn rename_thread(
    app: AppHandle,
    state: State<'_, AppState>,
    thread_id: String,
    title: String,
) -> Result<ThreadDetail, String> {
    let project_id = active_project_id(&state)?;
    let database_path = workbench_data_directory(&app)?.join(DATABASE_FILE);
    storage::initialize(&database_path)?;
    storage::rename_thread(&database_path, &project_id, &thread_id, &title)
}

#[tauri::command]
fn export_thread_markdown(
    app: AppHandle,
    state: State<'_, AppState>,
    thread_id: String,
) -> Result<Option<String>, String> {
    let project_id = active_project_id(&state)?;
    let database_path = workbench_data_directory(&app)?.join(DATABASE_FILE);
    storage::initialize(&database_path)?;
    let thread = storage::get_thread(&database_path, &project_id, &thread_id)?;
    let markdown = storage::thread_markdown(&database_path, &project_id, &thread_id)?;
    let file_name = format!("{}.md", safe_export_file_name(&thread.title));
    let Some(path) = rfd::FileDialog::new()
        .set_title("ThreadをMarkdownとして書き出す")
        .add_filter("Markdown", &["md"])
        .set_file_name(file_name)
        .save_file()
    else {
        return Ok(None);
    };
    fs::write(&path, markdown).map_err(|_| "ThreadのMarkdownを書き出せませんでした".to_string())?;
    Ok(Some(path.to_string_lossy().to_string()))
}

#[tauri::command]
fn delete_thread(
    app: AppHandle,
    state: State<'_, AppState>,
    thread_id: String,
) -> Result<(), String> {
    invalidate_core_prompt_draft(&state)?;
    let project_id = active_project_id(&state)?;
    let database_path = workbench_data_directory(&app)?.join(DATABASE_FILE);
    storage::initialize(&database_path)?;
    storage::delete_thread(&database_path, &project_id, &thread_id)
}

#[tauri::command]
fn set_message_context_inclusion(
    app: AppHandle,
    state: State<'_, AppState>,
    thread_id: String,
    message_id: String,
    included: bool,
) -> Result<ThreadDetail, String> {
    invalidate_core_prompt_draft(&state)?;
    let project_id = active_project_id(&state)?;
    let database_path = workbench_data_directory(&app)?.join(DATABASE_FILE);
    storage::initialize(&database_path)?;
    storage::set_message_context_inclusion(
        &database_path,
        &project_id,
        &thread_id,
        &message_id,
        included,
    )
}

#[tauri::command]
fn list_canonical_memos(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<CanonicalMemo>, String> {
    let project_id = active_project_id(&state)?;
    let database_path = workbench_data_directory(&app)?.join(DATABASE_FILE);
    storage::initialize(&database_path)?;
    storage::list_canonical_memos(&database_path, &project_id)
}

#[tauri::command]
fn set_markdown_status(
    state: State<'_, AppState>,
    relative_path: String,
    status: MarkdownStatus,
) -> Result<ProjectScan, String> {
    invalidate_core_prompt_draft(&state)?;
    let normalized_path = normalize_relative_path(&relative_path)?;
    let mut project = state
        .project
        .lock()
        .map_err(|_| "Projectの状態を更新できませんでした".to_string())?;
    let session = project
        .as_mut()
        .ok_or_else(|| "Projectを先に選択してください".to_string())?;
    ensure_project_root_unchanged(session)?;
    if !session.markdown_paths.contains(&normalized_path) {
        return Err("探索結果に含まれないテキスト資料は分類できません".to_string());
    }
    ensure_regular_file_without_symlink(&session.root, &normalized_path)?;

    let settings_directory = session
        .settings_directory
        .clone()
        .ok_or_else(|| "Project設定を読み込めませんでした".to_string())?;
    let mut settings: ProjectSettings = read_json(
        &settings_directory.join(PROJECT_SETTINGS_FILE),
        "Project設定",
    )?;
    validate_project_settings(
        &settings,
        &session.root,
        &project_id_for_root(&session.root),
    )?;
    if status == MarkdownStatus::Unclassified {
        settings.classifications.remove(&normalized_path);
    } else {
        settings
            .classifications
            .insert(normalized_path.clone(), status.clone());
    }
    save_project_settings(&settings_directory, &settings)?;
    session.settings = Some(settings);

    if let Some(entry) = session
        .scan
        .markdown_files
        .iter_mut()
        .find(|entry| entry.relative_path == normalized_path)
    {
        entry.status = status;
    }
    Ok(session.scan.clone())
}

#[tauri::command]
fn read_markdown_context(
    state: State<'_, AppState>,
    relative_path: String,
) -> Result<MarkdownContent, String> {
    let (root, expected_root_identity, normalized_path, max_bytes) =
        approved_file_path(&state, &relative_path, FileKind::Markdown)?;
    ensure_root_identity_matches(&root, &expected_root_identity)?;
    let path = root.join(&normalized_path);
    let content =
        read_utf8_file_limited(&path, max_bytes, &format!("テキスト資料: {relative_path}"))?;
    ensure_root_identity_matches(&root, &expected_root_identity)?;

    Ok(MarkdownContent {
        relative_path: normalized_path,
        content,
    })
}

#[tauri::command]
fn open_editor_file(
    state: State<'_, AppState>,
    relative_path: String,
) -> Result<EditorFile, String> {
    let (root, expected_root_identity, normalized_path, _) =
        approved_file_path(&state, &relative_path, FileKind::Markdown)?;
    ensure_root_identity_matches(&root, &expected_root_identity)?;
    let file = load_editor_file_from_root(&root, &normalized_path)?;
    ensure_root_identity_matches(&root, &expected_root_identity)?;
    Ok(file)
}

#[tauri::command]
fn create_editor_file(
    state: State<'_, AppState>,
    directory: String,
    file_name: String,
    extension: String,
) -> Result<EditorCreateResult, String> {
    invalidate_core_prompt_draft(&state)?;
    let mut project = state
        .project
        .lock()
        .map_err(|_| "Projectの状態を更新できませんでした".to_string())?;
    let session = project
        .as_mut()
        .ok_or_else(|| "Projectを先に選択してください".to_string())?;
    ensure_project_root_unchanged(session)?;

    if session.scan.candidate_count >= session.scan.limits.max_files {
        return Err(
            "探索件数の上限に達しているため、新規ファイルを一覧へ追加できません。先に探索上限を確認してください"
                .to_string(),
        );
    }

    let directory = validate_editor_directory(session, &directory)?;
    let file_name = validate_editor_file_name(&file_name, &extension)?;
    let relative_path = directory
        .as_ref()
        .map(|directory| format!("{directory}/{file_name}"))
        .unwrap_or_else(|| file_name.clone());
    let path = session.root.join(&relative_path);
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&path)
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                "同名ファイルがすでにあります。上書きせず、新しい名前を入力してください".to_string()
            } else {
                "新しいファイルを作成できませんでした".to_string()
            }
        })?;
    if file.flush().and_then(|_| file.sync_all()).is_err() {
        drop(file);
        let _ = fs::remove_file(&path);
        return Err("新しいファイルを安全に確定できませんでした".to_string());
    }

    ensure_project_root_unchanged(session)?;
    let editor_file = load_editor_file_from_root(&session.root, &relative_path)?;
    session.markdown_paths.insert(relative_path.clone());
    session.scan.markdown_files.push(FileEntry {
        relative_path,
        file_name,
        size_bytes: 0,
        status: MarkdownStatus::Unclassified,
    });
    session
        .scan
        .markdown_files
        .sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
    session.scan.candidate_count = session.scan.candidate_count.saturating_add(1);

    Ok(EditorCreateResult {
        file: editor_file,
        project: session.scan.clone(),
    })
}

#[tauri::command]
fn save_editor_file(
    state: State<'_, AppState>,
    relative_path: String,
    expected_revision: String,
    content: String,
) -> Result<EditorFile, String> {
    invalidate_core_prompt_draft(&state)?;
    if content.len() > EDITOR_MAX_FILE_BYTES {
        return Err("Editorで保存できる一件の上限は5MBです".to_string());
    }
    let normalized_path = normalize_relative_path(&relative_path)?;
    let mut project = state
        .project
        .lock()
        .map_err(|_| "Projectの状態を更新できませんでした".to_string())?;
    let session = project
        .as_mut()
        .ok_or_else(|| "Projectを先に選択してください".to_string())?;
    ensure_project_root_unchanged(session)?;
    if !session.markdown_paths.contains(&normalized_path) {
        return Err("探索結果に含まれないファイルは保存できません".to_string());
    }
    ensure_regular_file_without_symlink(&session.root, &normalized_path)?;
    let path = session.root.join(&normalized_path);
    atomic_replace_editor_file(
        &session.root,
        &session.root_identity,
        &path,
        &expected_revision,
        content.as_bytes(),
    )?;
    let editor_file = load_editor_file_from_root(&session.root, &normalized_path)?;
    if let Some(entry) = session
        .scan
        .markdown_files
        .iter_mut()
        .find(|entry| entry.relative_path == normalized_path)
    {
        let previous_size = entry.size_bytes;
        entry.size_bytes = editor_file.size_bytes;
        session.scan.total_size_bytes = session
            .scan
            .total_size_bytes
            .saturating_sub(previous_size)
            .saturating_add(editor_file.size_bytes);
    }
    Ok(editor_file)
}

fn invalidate_core_prompt_draft(state: &State<'_, AppState>) -> Result<(), String> {
    let mut pipeline = state
        .prompt_pipeline
        .lock()
        .map_err(|_| "送信候補の状態を安全に更新できませんでした".to_string())?;
    if pipeline.candidate_build_in_progress {
        return Err(
            "送信候補を組み立てている間は、この設定を変更できません。組立完了後にもう一度操作してください"
                .to_string(),
        );
    }
    pipeline.draft = None;
    Ok(())
}

fn load_editor_file_from_root(root: &Path, relative_path: &str) -> Result<EditorFile, String> {
    ensure_regular_file_without_symlink(root, relative_path)?;
    let path = root.join(relative_path);
    let metadata = fs::metadata(&path)
        .map_err(|_| "Editorでファイル情報を読み込めませんでした".to_string())?;
    if metadata.len() > EDITOR_MAX_FILE_BYTES as u64 {
        return Err("Editorで開ける一件の上限は5MBです。外部Editorで開いてください".to_string());
    }
    let bytes = read_file_limited(&path, EDITOR_MAX_FILE_BYTES as u64, "Editorファイル")?;
    let revision = editor_revision(&bytes);
    let content =
        String::from_utf8(bytes).map_err(|_| "Editorで扱える文字コードはUTF-8です".to_string())?;
    let file_name = Path::new(relative_path)
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "ファイル名を表示できませんでした".to_string())?
        .to_string();
    Ok(EditorFile {
        relative_path: relative_path.to_string(),
        file_name,
        size_bytes: content.len() as u64,
        line_count: content.split('\n').count(),
        content,
        revision,
    })
}

fn editor_revision(bytes: &[u8]) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{:016x}-{}", hash, bytes.len())
}

fn validate_editor_directory(
    session: &ProjectSession,
    directory: &str,
) -> Result<Option<String>, String> {
    let directory = directory.trim();
    if directory.is_empty() {
        return Ok(None);
    }
    let directory = normalize_relative_path(directory)?;
    if !session.scan.directories.contains(&directory) {
        return Err("探索済みのProjectフォルダだけを作成先に選べます".to_string());
    }
    if session
        .scan
        .excluded_folders
        .iter()
        .any(|excluded| directory == *excluded || directory.starts_with(&format!("{excluded}/")))
    {
        return Err("除外フォルダにはファイルを作成できません".to_string());
    }
    ensure_regular_directory_without_symlink(&session.root, &directory)?;
    Ok(Some(directory))
}

fn validate_editor_file_name(file_name: &str, extension: &str) -> Result<String, String> {
    let file_name = file_name.trim();
    let extension = extension.trim().to_ascii_lowercase();
    if !matches!(extension.as_str(), "md" | "txt") {
        return Err("新規ファイルの拡張子は.mdまたは.txtだけです".to_string());
    }
    if file_name.is_empty() || file_name.chars().count() > 120 {
        return Err("ファイル名は1〜120文字で入力してください".to_string());
    }
    if file_name.starts_with('.')
        || file_name.contains('/')
        || file_name.contains('\\')
        || file_name.contains('\0')
        || file_name.chars().any(char::is_control)
        || file_name
            .chars()
            .any(|character| matches!(character, '<' | '>' | ':' | '"' | '|' | '?' | '*'))
        || file_name.ends_with('.')
        || matches!(file_name, "." | "..")
    {
        return Err("隠し名やパス記号を含むファイル名は使えません".to_string());
    }
    let lower = file_name.to_ascii_lowercase();
    if lower.ends_with(".md") || lower.ends_with(".txt") {
        return Err("拡張子は右側の選択欄で指定してください".to_string());
    }
    Ok(format!("{file_name}.{extension}"))
}

fn ensure_regular_directory_without_symlink(
    root: &Path,
    relative_path: &str,
) -> Result<(), String> {
    project_root_identity(root)?;
    let mut current = root.to_path_buf();
    for component in Path::new(relative_path).components() {
        let Component::Normal(component) = component else {
            return Err("Project外を指すパスは扱えません".to_string());
        };
        current.push(component);
        let metadata = fs::symlink_metadata(&current)
            .map_err(|_| "選択したフォルダが見つかりません".to_string())?;
        if metadata.file_type().is_symlink() {
            return Err("シンボリックリンクのフォルダには作成できません".to_string());
        }
        if !metadata.is_dir() {
            return Err("作成先は通常フォルダではありません".to_string());
        }
    }
    Ok(())
}

fn atomic_replace_editor_file(
    project_root: &Path,
    expected_root_identity: &ProjectRootIdentity,
    path: &Path,
    expected_revision: &str,
    bytes: &[u8],
) -> Result<(), String> {
    let prepared = prepare_editor_file_write(path, bytes)?;
    commit_prepared_editor_file(
        project_root,
        expected_root_identity,
        path,
        expected_revision,
        prepared,
    )
}

struct PreparedEditorWrite {
    temporary_path: PathBuf,
}

impl Drop for PreparedEditorWrite {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.temporary_path);
    }
}

fn prepare_editor_file_write(path: &Path, bytes: &[u8]) -> Result<PreparedEditorWrite, String> {
    let original_permissions = fs::metadata(path)
        .map_err(|_| "保存前のファイル権限を確認できませんでした".to_string())?
        .permissions();
    let temporary_path = safe_fs::temporary_sibling_path(path, "editor-save")
        .map_err(|_| "保存用の一時ファイル名を作れませんでした".to_string())?;
    let mut temporary = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temporary_path)
        .map_err(|_| "同じフォルダに保存用一時ファイルを作れませんでした".to_string())?;
    if temporary.set_permissions(original_permissions).is_err() {
        drop(temporary);
        let _ = fs::remove_file(&temporary_path);
        return Err("保存用一時ファイルの権限を設定できませんでした".to_string());
    }
    if let Err(error) = temporary
        .write_all(bytes)
        .and_then(|_| temporary.flush())
        .and_then(|_| temporary.sync_all())
    {
        let _ = fs::remove_file(&temporary_path);
        return Err(format!("保存内容を安全に書き込めませんでした: {error}"));
    }
    Ok(PreparedEditorWrite { temporary_path })
}

fn commit_prepared_editor_file(
    project_root: &Path,
    expected_root_identity: &ProjectRootIdentity,
    path: &Path,
    expected_revision: &str,
    prepared: PreparedEditorWrite,
) -> Result<(), String> {
    let current_root_identity = project_root_identity(project_root)?;
    if &current_root_identity != expected_root_identity {
        return Err(
            "Projectのルートが保存中に差し替えられたため、元ファイルを変更せず停止しました"
                .to_string(),
        );
    }
    let relative_path = path
        .strip_prefix(project_root)
        .map_err(|_| "保存対象がProject外を指しています".to_string())?
        .to_string_lossy()
        .to_string();
    ensure_regular_file_without_symlink(project_root, &relative_path)?;
    let (current_bytes, checked_generation) = read_stable_file_for_editor_commit(
        path,
        EDITOR_MAX_FILE_BYTES as u64,
        "保存直前のEditorファイル",
    )
    .map_err(|_| {
        "EDITOR_CONFLICT: ファイルが外部で変更されています。未保存内容は保持しています。外部版を再読込みするか、編集内容を別の場所へ退避してください"
            .to_string()
    })?;
    if editor_revision(&current_bytes) != expected_revision {
        return Err(
            "EDITOR_CONFLICT: ファイルが外部で変更されています。未保存内容は保持しています。外部版を再読込みするか、編集内容を別の場所へ退避してください"
                .to_string(),
        );
    }
    let current_root_identity = project_root_identity(project_root)?;
    if &current_root_identity != expected_root_identity {
        return Err(
            "Projectのルートが保存中に差し替えられたため、元ファイルを変更せず停止しました"
                .to_string(),
        );
    }
    ensure_regular_file_without_symlink(project_root, &relative_path)?;
    let final_metadata = fs::symlink_metadata(path).map_err(|_| {
        "EDITOR_CONFLICT: 保存直前にファイルが変更されました。未保存内容は保持しています"
            .to_string()
    })?;
    if final_metadata.file_type().is_symlink()
        || !final_metadata.is_file()
        || file_generation(&final_metadata) != checked_generation
    {
        return Err(
            "EDITOR_CONFLICT: 保存直前にファイルが変更されました。未保存内容は保持しています"
                .to_string(),
        );
    }
    fs::rename(&prepared.temporary_path, path)
        .map_err(|_| "保存内容を元ファイルへ反映できませんでした".to_string())
}

#[tauri::command]
fn load_image_preview(
    state: State<'_, AppState>,
    relative_path: String,
) -> Result<ImagePreview, String> {
    let (root, expected_root_identity, normalized_path, max_bytes) =
        approved_file_path(&state, &relative_path, FileKind::Image)?;
    ensure_root_identity_matches(&root, &expected_root_identity)?;
    let path = root.join(&normalized_path);
    let source_bytes = read_file_limited(&path, max_bytes, "画像")?;
    ensure_root_identity_matches(&root, &expected_root_identity)?;
    ensure_regular_file_without_symlink(&root, &normalized_path)?;

    let mut reader = ImageReader::new(Cursor::new(source_bytes))
        .with_guessed_format()
        .map_err(|_| format!("画像形式を確認できませんでした: {relative_path}"))?;
    let mut image_limits = ImageLimits::default();
    image_limits.max_image_width = Some(16_384);
    image_limits.max_image_height = Some(16_384);
    image_limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(image_limits);
    let source = reader.decode().map_err(|_| {
        format!(
            "画像を読み込めませんでした。形式・寸法・メモリ上限を確認してください: {relative_path}"
        )
    })?;
    ensure_root_identity_matches(&root, &expected_root_identity)?;

    let source_width = source.width();
    let source_height = source.height();
    let scale = if source_width.max(source_height) >= 3_840 {
        0.05
    } else {
        0.20
    };
    let preview_width = ((source_width as f64 * scale).round() as u32).max(1);
    let preview_height = ((source_height as f64 * scale).round() as u32).max(1);
    let preview = source.resize_exact(
        preview_width,
        preview_height,
        image::imageops::FilterType::Triangle,
    );

    let output_format = match extension_for_path(&path).as_deref() {
        Some("png") => ImageFormat::Png,
        Some("jpg") => ImageFormat::Jpeg,
        _ => return Err("MVPで表示できる画像はPNGまたはJPGです".to_string()),
    };
    let mime = if output_format == ImageFormat::Png {
        "image/png"
    } else {
        "image/jpeg"
    };
    let mut bytes = Cursor::new(Vec::new());
    preview
        .write_to(&mut bytes, output_format)
        .map_err(|_| "プレビュー画像を作れませんでした".to_string())?;

    Ok(ImagePreview {
        relative_path: normalized_path,
        data_url: format!("data:{mime};base64,{}", STANDARD.encode(bytes.into_inner())),
        source_width,
        source_height,
        preview_width,
        preview_height,
    })
}

enum FileKind {
    Markdown,
    Image,
}

fn approved_file_path(
    state: &State<'_, AppState>,
    relative_path: &str,
    kind: FileKind,
) -> Result<(PathBuf, ProjectRootIdentity, String, u64), String> {
    let normalized_path = normalize_relative_path(relative_path)?;
    let project = state
        .project
        .lock()
        .map_err(|_| "Projectの状態を読めませんでした".to_string())?;
    let session = project
        .as_ref()
        .ok_or_else(|| "Projectを先に選択してください".to_string())?;
    ensure_project_root_unchanged(session)?;
    let allowed = match kind {
        FileKind::Markdown => &session.markdown_paths,
        FileKind::Image => &session.image_paths,
    };
    if !allowed.contains(&normalized_path) {
        return Err("探索結果に含まれないファイルは読み込めません".to_string());
    }
    ensure_regular_file_without_symlink(&session.root, &normalized_path)?;
    Ok((
        session.root.clone(),
        session.root_identity.clone(),
        normalized_path,
        session.scan.limits.max_total_bytes(),
    ))
}

fn ensure_regular_file_without_symlink(root: &Path, relative_path: &str) -> Result<(), String> {
    project_root_identity(root)?;
    let mut current = root.to_path_buf();
    for component in Path::new(relative_path).components() {
        let Component::Normal(component) = component else {
            return Err("Project外を指すパスは扱えません".to_string());
        };
        current.push(component);
        let metadata = fs::symlink_metadata(&current)
            .map_err(|_| "選択したファイルが見つかりません".to_string())?;
        if metadata.file_type().is_symlink() {
            return Err("シンボリックリンクになったファイルは読み込めません".to_string());
        }
    }
    if !fs::symlink_metadata(&current)
        .map_err(|_| "選択したファイルが見つかりません".to_string())?
        .is_file()
    {
        return Err("選択した項目は通常ファイルではありません".to_string());
    }
    Ok(())
}

fn prepare_contexts(
    session: &ProjectSession,
    database_path: &Path,
    project_id: &str,
    requests: Vec<PromptContextRequest>,
) -> Result<Vec<PreparedContext>, String> {
    ensure_project_root_unchanged(session)?;
    let mut seen = HashSet::new();
    let mut contexts = Vec::with_capacity(requests.len());
    let mut project_file_bytes = 0_u64;
    let max_project_file_bytes = session.scan.limits.max_total_bytes();
    for request in requests {
        match request {
            PromptContextRequest::ProjectFile {
                relative_path,
                role,
            } => {
                ensure_project_root_unchanged(session)?;
                let relative_path = normalize_relative_path(&relative_path)?;
                if !seen.insert(format!("file:{relative_path}")) {
                    return Err("同じテキスト資料を二度Contextに含めることはできません".to_string());
                }
                if !session.markdown_paths.contains(&relative_path) {
                    return Err(
                        "探索結果に含まれないテキスト資料は送信候補にできません".to_string()
                    );
                }
                ensure_regular_file_without_symlink(&session.root, &relative_path)?;
                let remaining = max_project_file_bytes
                    .checked_sub(project_file_bytes)
                    .ok_or_else(|| {
                        "選択Contextの現在容量がProjectの探索上限を超えています".to_string()
                    })?;
                let content = read_utf8_file_limited(
                    &session.root.join(&relative_path),
                    remaining,
                    &format!("テキスト資料: {relative_path}"),
                )?;
                ensure_project_root_unchanged(session)?;
                project_file_bytes = project_file_bytes
                    .checked_add(content.len() as u64)
                    .filter(|total| *total <= max_project_file_bytes)
                    .ok_or_else(|| {
                        "選択Contextの現在容量がProjectの探索上限を超えています。再探索するか、Contextを減らしてください"
                            .to_string()
                    })?;
                let entry = session
                    .scan
                    .markdown_files
                    .iter()
                    .find(|entry| entry.relative_path == relative_path)
                    .ok_or_else(|| "テキスト資料の状態を確認できませんでした".to_string())?;
                contexts.push(PreparedContext {
                    source_kind: ContextSourceKind::ProjectFile,
                    source_id: relative_path.clone(),
                    relative_path,
                    file_name: entry.file_name.clone(),
                    status: entry.status.clone(),
                    role,
                    content,
                });
            }
            PromptContextRequest::CanonicalMemo { memo_id, role } => {
                if !matches!(role, ContextRole::Reference) {
                    return Err(
                        "正典宣言メモは第一段階では参照Contextとしてだけ利用できます".to_string(),
                    );
                }
                if !seen.insert(format!("memo:{memo_id}")) {
                    return Err("同じ正典宣言メモを二度Contextに含めることはできません".to_string());
                }
                let memo = storage::get_canonical_memo(database_path, project_id, &memo_id)?;
                contexts.push(PreparedContext {
                    source_kind: ContextSourceKind::CanonicalMemo,
                    source_id: memo.id.clone(),
                    relative_path: format!("正典宣言メモ / {}", memo.id),
                    file_name: "正典宣言メモ".to_string(),
                    status: MarkdownStatus::Canonical,
                    role: ContextRole::Reference,
                    content: memo.user_input,
                });
            }
        }
    }
    Ok(contexts)
}

fn read_file_limited(path: &Path, max_bytes: u64, label: &str) -> Result<Vec<u8>, String> {
    let mut file = fs::File::open(path).map_err(|_| format!("{label}を開けませんでした"))?;
    read_open_file_limited(&mut file, max_bytes, label)
}

fn read_open_file_limited(
    file: &mut fs::File,
    max_bytes: u64,
    label: &str,
) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    file.take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|_| format!("{label}を読み込めませんでした"))?;
    if bytes.len() as u64 > max_bytes {
        return Err(format!(
            "{label}が現在の容量上限を超えています。再探索するか、対象を小さくしてください"
        ));
    }
    Ok(bytes)
}

fn read_stable_file_for_editor_commit(
    path: &Path,
    max_bytes: u64,
    label: &str,
) -> Result<(Vec<u8>, FileGeneration), String> {
    let mut file = fs::File::open(path).map_err(|_| format!("{label}を開けませんでした"))?;
    let before = file
        .metadata()
        .map_err(|_| format!("{label}の状態を確認できませんでした"))?;
    if !before.is_file() {
        return Err(format!("{label}は通常ファイルではありません"));
    }
    let before_generation = file_generation(&before);
    let bytes = read_open_file_limited(&mut file, max_bytes, label)?;
    let after_generation = file_generation(
        &file
            .metadata()
            .map_err(|_| format!("{label}の読込み後状態を確認できませんでした"))?,
    );
    let path_metadata = fs::symlink_metadata(path)
        .map_err(|_| format!("{label}の現在状態を確認できませんでした"))?;
    if path_metadata.file_type().is_symlink() || !path_metadata.is_file() {
        return Err(format!("{label}が読込み中に差し替えられました"));
    }
    let path_generation = file_generation(&path_metadata);
    if before_generation != after_generation || after_generation != path_generation {
        return Err(format!("{label}が読込み中に変更されました"));
    }
    Ok((bytes, after_generation))
}

fn file_generation(metadata: &fs::Metadata) -> FileGeneration {
    FileGeneration {
        length: metadata.len(),
        modified: metadata.modified().ok(),
        #[cfg(unix)]
        device: metadata.dev(),
        #[cfg(unix)]
        inode: metadata.ino(),
        #[cfg(unix)]
        modified_seconds: metadata.mtime(),
        #[cfg(unix)]
        modified_nanoseconds: metadata.mtime_nsec(),
        #[cfg(unix)]
        changed_seconds: metadata.ctime(),
        #[cfg(unix)]
        changed_nanoseconds: metadata.ctime_nsec(),
    }
}

fn read_utf8_file_limited(path: &Path, max_bytes: u64, label: &str) -> Result<String, String> {
    let bytes = read_file_limited(path, max_bytes, label)?;
    String::from_utf8(bytes).map_err(|_| format!("{label}はUTF-8ではないため読み込めません"))
}

fn is_likely_romaji_japanese(input: &str) -> bool {
    let trimmed = input.trim();
    if trimmed.is_empty()
        || trimmed.len() > ROMAJI_DETECTION_MAX_BYTES
        || !trimmed.chars().all(|character| {
            character.is_ascii_alphabetic()
                || character.is_ascii_whitespace()
                || matches!(character, '.' | ',' | '!' | '?' | '\'' | '-')
        })
    {
        return false;
    }

    let words: Vec<_> = trimmed
        .split(|character: char| !character.is_ascii_alphabetic())
        .filter(|word| !word.is_empty())
        .collect();
    let letter_count: usize = words.iter().map(|word| word.len()).sum();
    if letter_count < 8
        || words.is_empty()
        || words.iter().any(|word| word.len() > ROMAJI_WORD_MAX_BYTES)
        || !words.iter().all(|word| is_romaji_word(word))
    {
        return false;
    }

    (trimmed.contains('.') || trimmed.contains(','))
        || words.iter().any(|word| {
            let normalized = word.to_ascii_lowercase();
            [
                "ohayou", "konnichi", "konban", "arigatou", "sayonara", "desu", "masu", "kudasai",
            ]
            .iter()
            .any(|signal| normalized.contains(signal))
        })
}

fn is_romaji_word(word: &str) -> bool {
    const SYLLABLES: &[&str] = &[
        "bya", "byu", "byo", "cha", "chu", "cho", "dya", "dyu", "dyo", "gya", "gyu", "gyo", "hya",
        "hyu", "hyo", "ja", "ju", "jo", "jya", "jyu", "jyo", "kya", "kyu", "kyo", "mya", "myu",
        "myo", "nya", "nyu", "nyo", "pya", "pyu", "pyo", "rya", "ryu", "ryo", "sha", "shu", "sho",
        "sya", "syu", "syo", "tya", "tyu", "tyo", "zya", "zyu", "zyo", "ba", "bi", "bu", "be",
        "bo", "chi", "da", "de", "do", "fu", "ga", "gi", "gu", "ge", "go", "ha", "hi", "hu", "he",
        "ho", "ji", "ka", "ki", "ku", "ke", "ko", "ma", "mi", "mu", "me", "mo", "na", "ni", "nu",
        "ne", "no", "pa", "pi", "pu", "pe", "po", "ra", "ri", "ru", "re", "ro", "sa", "shi", "si",
        "su", "se", "so", "ta", "te", "to", "tsu", "tu", "wa", "wo", "ya", "yu", "yo", "za", "zi",
        "zu", "ze", "zo", "a", "i", "u", "e", "o",
    ];

    fn parse(bytes: &[u8], index: usize, memo: &mut [Option<bool>]) -> bool {
        if index == bytes.len() {
            return true;
        }
        if let Some(result) = memo[index] {
            return result;
        }

        let doubled_consonant = index + 1 < bytes.len()
            && bytes[index] == bytes[index + 1]
            && !matches!(bytes[index], b'a' | b'i' | b'u' | b'e' | b'o' | b'n');
        if doubled_consonant && parse(bytes, index + 1, memo) {
            memo[index] = Some(true);
            return true;
        }

        if bytes[index] == b'n' {
            let next_is_vowel_or_y = bytes
                .get(index + 1)
                .is_some_and(|next| matches!(next, b'a' | b'i' | b'u' | b'e' | b'o' | b'y'));
            if !next_is_vowel_or_y && parse(bytes, index + 1, memo) {
                memo[index] = Some(true);
                return true;
            }
        }

        let remainder = &bytes[index..];
        let result = SYLLABLES.iter().any(|syllable| {
            let syllable = syllable.as_bytes();
            remainder.starts_with(syllable) && parse(bytes, index + syllable.len(), memo)
        });
        memo[index] = Some(result);
        result
    }

    let normalized = word.to_ascii_lowercase();
    let bytes = normalized.as_bytes();
    let mut memo = vec![None; bytes.len()];
    parse(bytes, 0, &mut memo)
}

fn append_runtime_system_instruction(system_prompt: String, instruction: &str) -> String {
    if system_prompt.is_empty() {
        return instruction.to_string();
    }
    let separator = if system_prompt.ends_with("\n\n") {
        ""
    } else if system_prompt.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    format!("{system_prompt}{separator}{instruction}")
}

fn build_prompt_candidate_from_parts(
    base_system_prompt: String,
    contexts: Vec<PreparedContext>,
    user_input: String,
    canonical_declaration: bool,
    history: &[ConversationTurn],
    provider_target: ProviderTarget,
    romaji_assist_mode: RomajiAssistMode,
) -> PromptCandidate {
    let romaji_detected = is_likely_romaji_japanese(&user_input);
    let romaji_applied = !user_input.trim().is_empty()
        && match romaji_assist_mode {
            RomajiAssistMode::Auto => romaji_detected,
            RomajiAssistMode::ForceOn => true,
            RomajiAssistMode::Off => false,
        };
    let system_prompt = if romaji_applied {
        append_runtime_system_instruction(base_system_prompt, ROMAJI_ASSIST_INSTRUCTION)
    } else {
        base_system_prompt
    };
    let romaji_assist = RomajiAssistInfo {
        mode: romaji_assist_mode,
        detected: romaji_detected,
        applied: romaji_applied,
        instruction: romaji_applied.then(|| ROMAJI_ASSIST_INSTRUCTION.to_string()),
    };
    let mut prompt_body = String::new();
    for (index, context) in contexts.iter().enumerate() {
        if !prompt_body.is_empty() {
            prompt_body.push_str("\n\n");
        }
        let source = match context.source_kind {
            ContextSourceKind::ProjectFile => {
                format!("File: {} ({})", context.file_name, context.relative_path)
            }
            ContextSourceKind::CanonicalMemo => {
                format!("Canonical declaration memo: {}", context.source_id)
            }
        };
        prompt_body.push_str(&format!(
            "[Context {}]\nStatus: {}\nRole: {}\n{}\n{}",
            index + 1,
            status_label(&context.status),
            role_label(&context.role),
            source,
            context.content
        ));
    }
    if !prompt_body.is_empty() {
        prompt_body.push_str("\n\n");
    }
    prompt_body.push_str(&format!(
        "[User Input]\nCanonical declaration: {}\n{}",
        if canonical_declaration { "yes" } else { "no" },
        user_input
    ));

    let conversation_history: Vec<_> = history
        .iter()
        .map(|turn| ConversationHistoryItem {
            turn: turn.thread_turn,
            message_id: turn.message_id.clone(),
            user_prompt: turn.prompt_body.clone(),
            assistant_response: turn.response_text.clone(),
        })
        .collect();
    let mut preview_sections = Vec::new();
    if !system_prompt.is_empty() {
        preview_sections.push(format!("[System Prompt]\n{system_prompt}"));
    }
    for turn in &conversation_history {
        preview_sections.push(format!(
            "[Conversation History / User / Turn {}]\n{}\n\n[Conversation History / Assistant / Turn {}]\n{}",
            turn.turn, turn.user_prompt, turn.turn, turn.assistant_response
        ));
    }
    preview_sections.push(format!("[Current User Message]\n{prompt_body}"));
    let preview_text = preview_sections.join("\n\n");

    PromptCandidate {
        system_prompt,
        contexts,
        conversation_history,
        user_input: user_input.clone(),
        canonical_declaration,
        user_input_diff: UserInputDiff {
            original: user_input.clone(),
            sent: user_input,
            has_changes: false,
        },
        prompt_body,
        preview_text,
        provider_target,
        romaji_assist,
    }
}

fn status_label(status: &MarkdownStatus) -> &'static str {
    match status {
        MarkdownStatus::Canonical => "canonical",
        MarkdownStatus::Noncanonical => "noncanonical",
        MarkdownStatus::Unreviewed => "unreviewed",
        MarkdownStatus::Rejected => "rejected",
        MarkdownStatus::Unclassified => "unclassified",
    }
}

fn role_label(role: &ContextRole) -> &'static str {
    match role {
        ContextRole::Reference => "reference",
        ContextRole::Negative => "negative",
    }
}

fn workbench_data_directory(app: &AppHandle) -> Result<PathBuf, String> {
    let documents = app
        .path()
        .document_dir()
        .map_err(|_| "Documentsフォルダを確認できませんでした".to_string())?;
    let directory = documents.join(DATA_DIRECTORY_NAME);
    fs::create_dir_all(&directory)
        .map_err(|_| "f-Workbenchのデータフォルダを作成できませんでした".to_string())?;
    Ok(directory)
}

fn load_workbench_settings(data_directory: &Path) -> Result<WorkbenchSettings, String> {
    let path = data_directory.join(WORKBENCH_SETTINGS_FILE);
    if !path.exists() {
        return Ok(WorkbenchSettings::default());
    }
    let settings: WorkbenchSettings = read_json(&path, "Workbench設定")?;
    settings.scan_limits.validate()?;
    if settings.model_cache_days == 0 {
        return Err("モデル一覧キャッシュの日数は1以上にしてください".to_string());
    }
    Ok(settings)
}

fn save_workbench_settings(
    data_directory: &Path,
    settings: &WorkbenchSettings,
) -> Result<(), String> {
    settings.scan_limits.validate()?;
    if settings.model_cache_days == 0 {
        return Err("モデル一覧キャッシュの日数は1以上にしてください".to_string());
    }
    write_json(
        &data_directory.join(WORKBENCH_SETTINGS_FILE),
        settings,
        "Workbench設定",
    )
}

fn model_cache_path(data_directory: &Path, provider_id: &str) -> Result<PathBuf, String> {
    let file_name = match provider_id {
        provider::OPENAI_PROVIDER_ID => OPENAI_MODELS_CACHE_FILE,
        provider::XAI_PROVIDER_ID => XAI_MODELS_CACHE_FILE,
        provider::GEMINI_PROVIDER_ID => GEMINI_MODELS_CACHE_FILE,
        provider::ANTHROPIC_PROVIDER_ID => ANTHROPIC_MODELS_CACHE_FILE,
        _ => return Err("モデル一覧キャッシュを扱えないProviderです".to_string()),
    };
    Ok(data_directory
        .join(PROVIDER_CACHE_DIRECTORY)
        .join(file_name))
}

fn active_project_id(state: &State<'_, AppState>) -> Result<String, String> {
    state
        .project
        .lock()
        .map_err(|_| "Projectの状態を読めませんでした".to_string())?
        .as_ref()
        .and_then(|session| session.settings.as_ref())
        .map(|settings| settings.project_id.clone())
        .ok_or_else(|| "Projectを先に選択してください".to_string())
}

fn unix_now() -> Result<i64, String> {
    i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| "現在時刻を確認できませんでした".to_string())?
            .as_secs(),
    )
    .map_err(|_| "現在時刻を扱えませんでした".to_string())
}

fn new_runtime_id(prefix: &str) -> Result<String, String> {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "送信候補IDを作成できませんでした".to_string())?;
    Ok(format!(
        "{prefix}-{}-{}",
        duration.as_secs(),
        duration.subsec_nanos()
    ))
}

fn safe_export_file_name(title: &str) -> String {
    let safe: String = title
        .chars()
        .take(80)
        .map(|character| {
            if character.is_control()
                || matches!(
                    character,
                    '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'
                )
            {
                '_'
            } else {
                character
            }
        })
        .collect();
    let safe = safe.trim().trim_matches('.');
    if safe.is_empty() {
        "f-Workbench-Thread".to_string()
    } else {
        safe.to_string()
    }
}

fn open_project_session(
    root: PathBuf,
    limits: ScanLimits,
    data_directory: &Path,
) -> Result<ProjectSession, String> {
    let selected_metadata =
        fs::symlink_metadata(&root).map_err(|_| "選んだフォルダを開けませんでした".to_string())?;
    if selected_metadata.file_type().is_symlink() || !selected_metadata.is_dir() {
        return Err(
            "Projectにはシンボリックリンクではない通常フォルダを選んでください".to_string(),
        );
    }
    let root =
        fs::canonicalize(&root).map_err(|_| "選んだフォルダを開けませんでした".to_string())?;
    project_root_identity(&root)?;
    let project_id = project_id_for_root(&root);
    let legacy_project_id = legacy_project_id_for_root(&root);
    let settings_directory =
        migrate_legacy_project_data(data_directory, &root, &legacy_project_id, &project_id)?;
    let settings_path = settings_directory.join(PROJECT_SETTINGS_FILE);
    let settings = if settings_path.exists() {
        let settings: ProjectSettings = read_json(&settings_path, "Project設定")?;
        validate_project_settings(&settings, &root, &project_id)?;
        settings
    } else {
        let settings = ProjectSettings {
            project_id,
            root_path: root.to_string_lossy().to_string(),
            ..ProjectSettings::default()
        };
        fs::create_dir_all(&settings_directory)
            .map_err(|_| "Project設定フォルダを作成できませんでした".to_string())?;
        save_project_settings(&settings_directory, &settings)?;
        let system_prompt_path = settings_directory.join(SYSTEM_PROMPT_FILE);
        if !system_prompt_path.exists() {
            safe_fs::atomic_write(&system_prompt_path, b"")
                .map_err(|_| "System Promptの初期ファイルを作成できませんでした".to_string())?;
        }
        settings
    };
    build_project_session(root, limits, settings, settings_directory, None)
}

fn build_project_session(
    root: PathBuf,
    limits: ScanLimits,
    settings: ProjectSettings,
    settings_directory: PathBuf,
    expected_root_identity: Option<&ProjectRootIdentity>,
) -> Result<ProjectSession, String> {
    let mut session = build_session_with_metadata(
        root,
        limits,
        settings.excluded_folders.clone(),
        &settings.classifications,
        expected_root_identity,
    )?;
    session.settings = Some(settings);
    session.settings_directory = Some(settings_directory);
    Ok(session)
}

fn project_settings_directory(data_directory: &Path, root: &Path, project_id: &str) -> PathBuf {
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("Project");
    let safe_name: String = name
        .chars()
        .map(|character| match character {
            '/' | '\\' | ':' => '-',
            _ => character,
        })
        .collect();
    data_directory
        .join(PROJECT_SETTINGS_DIRECTORY)
        .join(format!("{safe_name}--{project_id}"))
}

fn project_id_for_root(root: &Path) -> String {
    format!("{:016x}", project_hash_for_root(root))
}

fn legacy_project_id_for_root(root: &Path) -> String {
    format!("{:08x}", project_hash_for_root(root) & 0xffff_ffff)
}

fn project_hash_for_root(root: &Path) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in root.to_string_lossy().as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn migrate_legacy_project_data(
    data_directory: &Path,
    root: &Path,
    legacy_project_id: &str,
    project_id: &str,
) -> Result<PathBuf, String> {
    let settings_directory = project_settings_directory(data_directory, root, project_id);
    let legacy_directory = project_settings_directory(data_directory, root, legacy_project_id);
    if settings_directory.exists() && legacy_directory.exists() {
        return Err(
            "新旧両方のProject設定フォルダがあります。自動で統合せず、内容確認のため停止しました"
                .to_string(),
        );
    }

    let migration_source = if settings_directory.exists() {
        Some(settings_directory.clone())
    } else if legacy_directory.exists() {
        Some(legacy_directory.clone())
    } else {
        None
    };
    if let Some(source) = migration_source.as_ref() {
        let settings_path = source.join(PROJECT_SETTINGS_FILE);
        if settings_path.exists() {
            let settings: ProjectSettings = read_json(&settings_path, "Project設定")?;
            if settings.root_path != root.to_string_lossy()
                || !matches!(
                    settings.project_id.as_str(),
                    value if value == legacy_project_id || value == project_id
                )
            {
                return Err("旧Project設定が選択したフォルダと一致しません".to_string());
            }
        }
    }

    let database_path = data_directory.join(DATABASE_FILE);
    storage::migrate_project_id(
        &database_path,
        legacy_project_id,
        project_id,
        &root.to_string_lossy(),
    )?;

    if let Some(source) = migration_source {
        let settings_path = source.join(PROJECT_SETTINGS_FILE);
        if settings_path.exists() {
            let mut settings: ProjectSettings = read_json(&settings_path, "Project設定")?;
            if settings.project_id != project_id {
                settings.project_id = project_id.to_string();
                save_project_settings(&source, &settings)?;
            }
        }
        if source == legacy_directory {
            fs::create_dir_all(
                settings_directory
                    .parent()
                    .ok_or_else(|| "Project設定の保存先を確認できませんでした".to_string())?,
            )
            .map_err(|_| "Project設定フォルダを準備できませんでした".to_string())?;
            fs::rename(&legacy_directory, &settings_directory)
                .map_err(|_| "旧Project設定フォルダを新しいIDへ移行できませんでした".to_string())?;
        }
    }
    Ok(settings_directory)
}

fn validate_project_settings(
    settings: &ProjectSettings,
    root: &Path,
    expected_project_id: &str,
) -> Result<(), String> {
    if settings.project_id != expected_project_id || settings.root_path != root.to_string_lossy() {
        return Err("Project設定が選択したフォルダと一致しません".to_string());
    }
    normalize_exclusions(settings.excluded_folders.clone())?;
    for path in settings.classifications.keys() {
        normalize_relative_path(path)?;
    }
    Ok(())
}

fn save_project_settings(directory: &Path, settings: &ProjectSettings) -> Result<(), String> {
    write_json(
        &directory.join(PROJECT_SETTINGS_FILE),
        settings,
        "Project設定",
    )
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path, label: &str) -> Result<T, String> {
    let text = fs::read_to_string(path).map_err(|_| format!("{label}を読み込めませんでした"))?;
    serde_json::from_str(&text)
        .map_err(|_| format!("{label}の形式を読み込めませんでした。ファイルを確認してください"))
}

fn write_json<T: Serialize>(path: &Path, value: &T, label: &str) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value)
        .map_err(|_| format!("{label}を保存する内容を作れませんでした"))?;
    safe_fs::atomic_write(path, format!("{text}\n").as_bytes())
        .map_err(|_| format!("{label}を保存できませんでした"))
}

fn project_settings_directory_from_state(state: &State<'_, AppState>) -> Result<PathBuf, String> {
    state
        .project
        .lock()
        .map_err(|_| "Projectの状態を読めませんでした".to_string())?
        .as_ref()
        .and_then(|session| session.settings_directory.clone())
        .ok_or_else(|| "Projectを先に選択してください".to_string())
}

fn read_system_prompt(settings_directory: &Path) -> Result<String, String> {
    let path = settings_directory.join(SYSTEM_PROMPT_FILE);
    if !path.exists() {
        return Ok(String::new());
    }
    fs::read_to_string(path).map_err(|_| "System Promptを読み込めませんでした".to_string())
}

#[cfg(test)]
fn build_session(
    root: PathBuf,
    limits: ScanLimits,
    excluded_folders: Vec<String>,
) -> Result<ProjectSession, String> {
    build_session_with_metadata(root, limits, excluded_folders, &BTreeMap::new(), None)
}

fn build_session_with_metadata(
    root: PathBuf,
    limits: ScanLimits,
    excluded_folders: Vec<String>,
    classifications: &BTreeMap<String, MarkdownStatus>,
    expected_root_identity: Option<&ProjectRootIdentity>,
) -> Result<ProjectSession, String> {
    let selected_metadata =
        fs::symlink_metadata(&root).map_err(|_| "選んだフォルダを開けませんでした".to_string())?;
    if selected_metadata.file_type().is_symlink() || !selected_metadata.is_dir() {
        return Err("Projectのルートが通常フォルダではありません".to_string());
    }
    let root =
        fs::canonicalize(&root).map_err(|_| "選んだフォルダを開けませんでした".to_string())?;
    let root_identity = project_root_identity(&root)?;
    if expected_root_identity.is_some_and(|expected| expected != &root_identity) {
        return Err("Projectのルートが操作開始後に差し替えられたため停止しました".to_string());
    }

    let excluded_folders = normalize_exclusions(excluded_folders)?;
    let mut scanner = Scanner::new(root.clone(), limits.clone(), excluded_folders.clone());
    scanner.visit_directory(&root)?;
    for excluded in &excluded_folders {
        if !scanner.directories.contains(excluded) {
            scanner.directories.push(excluded.clone());
        }
    }
    scanner
        .markdown_files
        .sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
    scanner
        .image_files
        .sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
    scanner.directories.sort();
    for entry in &mut scanner.markdown_files {
        if let Some(status) = classifications.get(&entry.relative_path) {
            entry.status = status.clone();
        }
    }

    let project_name = root
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("選択したProject")
        .to_string();
    let markdown_paths = scanner
        .markdown_files
        .iter()
        .map(|entry| entry.relative_path.clone())
        .collect();
    let image_paths = scanner
        .image_files
        .iter()
        .map(|entry| entry.relative_path.clone())
        .collect();
    let final_root_identity = project_root_identity(&root)?;
    if final_root_identity != root_identity
        || expected_root_identity.is_some_and(|expected| expected != &final_root_identity)
    {
        return Err("Projectのルートが探索中に差し替えられたため停止しました".to_string());
    }

    Ok(ProjectSession {
        root: root.clone(),
        root_identity,
        markdown_paths,
        image_paths,
        scan: ProjectScan {
            root_path: root.to_string_lossy().to_string(),
            project_name,
            markdown_files: scanner.markdown_files,
            image_files: scanner.image_files,
            directories: scanner.directories,
            excluded_folders,
            candidate_count: scanner.candidate_count,
            total_size_bytes: scanner.total_size_bytes,
            limit_reached: scanner.limit_reached,
            skipped_unreadable_count: scanner.skipped_unreadable_count,
            limits,
        },
        settings: None,
        settings_directory: None,
    })
}

fn project_root_identity(root: &Path) -> Result<ProjectRootIdentity, String> {
    let metadata =
        fs::symlink_metadata(root).map_err(|_| "Projectのルートが見つかりません".to_string())?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("Projectのルートが通常フォルダではなくなりました".to_string());
    }
    let canonical_path =
        fs::canonicalize(root).map_err(|_| "Projectのルートを確認できませんでした".to_string())?;
    if canonical_path != root {
        return Err("Projectのルートが別の場所を指しています".to_string());
    }
    Ok(ProjectRootIdentity {
        canonical_path,
        #[cfg(unix)]
        device: std::os::unix::fs::MetadataExt::dev(&metadata),
        #[cfg(unix)]
        inode: std::os::unix::fs::MetadataExt::ino(&metadata),
    })
}

fn ensure_project_root_unchanged(session: &ProjectSession) -> Result<(), String> {
    ensure_root_identity_matches(&session.root, &session.root_identity)
}

fn ensure_root_identity_matches(root: &Path, expected: &ProjectRootIdentity) -> Result<(), String> {
    let current = project_root_identity(root)?;
    if &current != expected {
        return Err(
            "Projectのルートが選択後に差し替えられたため、安全のため操作を停止しました。元のフォルダを確認して選び直してください"
                .to_string(),
        );
    }
    Ok(())
}

struct Scanner {
    root: PathBuf,
    limits: ScanLimits,
    excluded: HashSet<String>,
    markdown_files: Vec<FileEntry>,
    image_files: Vec<FileEntry>,
    directories: Vec<String>,
    candidate_count: u32,
    total_size_bytes: u64,
    limit_reached: bool,
    skipped_unreadable_count: u32,
}

impl Scanner {
    fn new(root: PathBuf, limits: ScanLimits, excluded_folders: Vec<String>) -> Self {
        Self {
            root,
            limits,
            excluded: excluded_folders.into_iter().collect(),
            markdown_files: Vec::new(),
            image_files: Vec::new(),
            directories: Vec::new(),
            candidate_count: 0,
            total_size_bytes: 0,
            limit_reached: false,
            skipped_unreadable_count: 0,
        }
    }

    fn visit_directory(&mut self, directory: &Path) -> Result<(), String> {
        if self.limit_reached {
            return Ok(());
        }
        let entries = match fs::read_dir(directory) {
            Ok(entries) => entries,
            Err(_) => {
                self.skipped_unreadable_count = self.skipped_unreadable_count.saturating_add(1);
                return Ok(());
            }
        };

        for entry in entries {
            if self.limit_reached {
                break;
            }
            let entry = match entry {
                Ok(entry) => entry,
                Err(_) => {
                    self.skipped_unreadable_count = self.skipped_unreadable_count.saturating_add(1);
                    continue;
                }
            };
            let file_name = entry.file_name();
            let path = entry.path();
            let metadata = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(_) => {
                    self.skipped_unreadable_count = self.skipped_unreadable_count.saturating_add(1);
                    continue;
                }
            };
            if is_hidden_entry(&file_name, &metadata) {
                continue;
            }
            if metadata.file_type().is_symlink() {
                continue;
            }
            let relative_path = relative_display_path(&self.root, &path)?;
            if metadata.is_dir() {
                if self.excluded.contains(&relative_path) {
                    continue;
                }
                self.directories.push(relative_path);
                self.visit_directory(&path)?;
                continue;
            }
            if !metadata.is_file() {
                continue;
            }
            let extension = extension_for_path(&path);
            let Some(kind) = extension.as_deref().and_then(candidate_kind) else {
                continue;
            };
            let size_bytes = metadata.len();
            let next_count = self.candidate_count.saturating_add(1);
            let next_total = self.total_size_bytes.saturating_add(size_bytes);
            if next_count > self.limits.max_files || next_total > self.limits.max_total_bytes() {
                self.limit_reached = true;
                break;
            }
            self.candidate_count = next_count;
            self.total_size_bytes = next_total;
            let entry = FileEntry {
                file_name: file_name.to_string_lossy().to_string(),
                relative_path,
                size_bytes,
                status: MarkdownStatus::Unclassified,
            };
            match kind {
                FileKind::Markdown => self.markdown_files.push(entry),
                FileKind::Image => self.image_files.push(entry),
            }
        }
        Ok(())
    }
}

fn candidate_kind(extension: &str) -> Option<FileKind> {
    match extension {
        "md" | "txt" => Some(FileKind::Markdown),
        "png" | "jpg" => Some(FileKind::Image),
        _ => None,
    }
}

fn extension_for_path(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.to_ascii_lowercase())
}

fn is_hidden_name(name: &std::ffi::OsStr) -> bool {
    name.to_string_lossy().starts_with('.')
}

fn is_hidden_entry(name: &std::ffi::OsStr, metadata: &fs::Metadata) -> bool {
    if is_hidden_name(name) {
        return true;
    }

    #[cfg(target_os = "macos")]
    {
        const UF_HIDDEN: u32 = 0x0000_8000;
        std::os::darwin::fs::MetadataExt::st_flags(metadata) & UF_HIDDEN != 0
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = metadata;
        false
    }
}

fn relative_display_path(root: &Path, path: &Path) -> Result<String, String> {
    let relative = path
        .strip_prefix(root)
        .map_err(|_| "Project外のファイルは扱えません".to_string())?;
    normalize_relative_path(&relative.to_string_lossy())
}

fn normalize_exclusions(exclusions: Vec<String>) -> Result<Vec<String>, String> {
    let mut unique = HashSet::new();
    for path in exclusions {
        unique.insert(normalize_relative_path(&path)?);
    }
    let mut normalized: Vec<_> = unique.into_iter().collect();
    normalized.sort();
    Ok(normalized)
}

fn normalize_relative_path(path: &str) -> Result<String, String> {
    let path = Path::new(path);
    if path.is_absolute() {
        return Err("Project内の相対パスだけを指定できます".to_string());
    }
    let mut components = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => components.push(part.to_string_lossy().to_string()),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err("Project外を指すパスは扱えません".to_string())
            }
        }
    }
    if components.is_empty() {
        return Err("空のパスは扱えません".to_string());
    }
    Ok(components.join("/"))
}

fn main() {
    let app = tauri::Builder::default()
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            load_startup_project,
            select_project,
            rescan_project,
            get_system_prompt,
            save_system_prompt,
            reload_project_settings,
            open_workbench_data_directory,
            set_markdown_status,
            build_prompt_candidate,
            approve_prompt_candidate,
            send_approved_prompt,
            get_exit_block_reason,
            get_pending_exchange,
            retry_pending_exchange_save,
            discard_pending_exchange,
            convert_romaji_selection,
            validate_joyo_kanji,
            get_provider_api_key_status,
            save_provider_api_key,
            delete_provider_api_key,
            get_qwen_workspace_settings,
            save_qwen_workspace_id,
            get_local_provider_status,
            get_provider_model_cache,
            refresh_provider_models,
            set_model_cache_days,
            list_threads,
            search_threads,
            get_thread,
            rename_thread,
            export_thread_markdown,
            delete_thread,
            set_message_context_inclusion,
            list_canonical_memos,
            read_markdown_context,
            open_editor_file,
            create_editor_file,
            save_editor_file,
            load_image_preview
        ])
        .build(tauri::generate_context!())
        .expect("f-Workbenchを起動できませんでした");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::ExitRequested { api, .. } = event {
            let blocked_reason = match app_handle.try_state::<AppState>() {
                Some(state) => match state.prompt_pipeline.lock() {
                    Ok(pipeline) => pipeline_exit_block_reason(&pipeline),
                    Err(_) => Some("state_unavailable"),
                },
                None => Some("state_unavailable"),
            };
            if let Some(reason) = blocked_reason {
                api.prevent_exit();
                let _ = app_handle.emit("workbench-exit-blocked", reason);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        sync::atomic::{AtomicU64, Ordering},
        time::{SystemTime, UNIX_EPOCH},
    };

    static TEMPORARY_PROJECT_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    fn temporary_project() -> PathBuf {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        let sequence = TEMPORARY_PROJECT_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("f-workbench-scanner-{suffix}-{sequence}"));
        fs::create_dir_all(&root).expect("create temporary project");
        fs::canonicalize(root).expect("canonicalize temporary project")
    }

    #[test]
    fn scanner_recurses_but_skips_hidden_and_excluded_directories() {
        let root = temporary_project();
        fs::write(root.join("root.md"), "root").expect("write root markdown");
        fs::create_dir_all(root.join("nested")).expect("create nested folder");
        fs::write(root.join("nested/child.md"), "child").expect("write nested markdown");
        fs::write(root.join("nested/body.txt"), "plain text").expect("write nested text");
        fs::write(root.join("ignored.rtf"), "unsupported").expect("write unsupported text");
        fs::create_dir_all(root.join(".hidden")).expect("create hidden folder");
        fs::write(root.join(".hidden/secret.md"), "secret").expect("write hidden markdown");
        fs::create_dir_all(root.join("excluded")).expect("create excluded folder");
        fs::write(root.join("excluded/ignored.md"), "ignored").expect("write excluded markdown");

        let session = build_session(
            root.clone(),
            ScanLimits::default(),
            vec!["excluded".to_string()],
        )
        .expect("scan project");
        let paths: Vec<_> = session
            .scan
            .markdown_files
            .iter()
            .map(|file| file.relative_path.as_str())
            .collect();

        assert_eq!(paths, vec!["nested/body.txt", "nested/child.md", "root.md"]);
        assert!(session.scan.directories.contains(&"nested".to_string()));
        assert!(!session.scan.directories.contains(&".hidden".to_string()));
        assert!(session.scan.directories.contains(&"excluded".to_string()));

        fs::remove_dir_all(root).expect("remove temporary project");
    }

    #[test]
    fn plain_text_file_is_read_without_conversion_for_context() {
        let root = temporary_project();
        fs::write(root.join("body.txt"), "first line\nsecond line")
            .expect("write plain text context");
        let session =
            build_session(root.clone(), ScanLimits::default(), Vec::new()).expect("scan project");

        let contexts = prepare_contexts(
            &session,
            &root.join("unused.sqlite3"),
            "project-test",
            vec![PromptContextRequest::ProjectFile {
                relative_path: "body.txt".to_string(),
                role: ContextRole::Reference,
            }],
        )
        .expect("prepare plain text context");

        assert_eq!(contexts.len(), 1);
        assert_eq!(contexts[0].content, "first line\nsecond line");
        assert_eq!(contexts[0].status, MarkdownStatus::Unclassified);

        fs::remove_dir_all(root).expect("remove temporary project");
    }

    #[test]
    fn canonical_memo_context_is_resolved_by_project_and_fixed_as_reference() {
        let root = temporary_project();
        let session =
            build_session(root.clone(), ScanLimits::default(), Vec::new()).expect("scan project");
        let database_path = root.join("context-test.sqlite3");
        storage::initialize(&database_path).expect("initialize database");
        storage::save_exchange(
            &database_path,
            SaveExchange {
                project_id: "project-test",
                project_root: "/project-test",
                thread_id: "thread-context-test",
                create_thread: true,
                message_id: "message-context-test",
                canonical_memo_id: Some("canonical-context-test"),
                created_at_unix: 1,
                original_user_input: "canonical fact",
                sent_user_input: "canonical fact",
                canonical_declaration: true,
                system_prompt: "",
                prompt_body: "prompt",
                final_prompt_preview: "preview",
                contexts_json: "[]",
                history_message_ids_json: "[]",
                provider: "LM Studio（LOCAL）",
                model_id: "qwen-test",
                provider_response_id: "",
                response_text: "response",
                finish_reason: Some("stop"),
                input_tokens: Some(1),
                output_tokens: Some(1),
                reasoning_tokens: Some(0),
                total_tokens: Some(2),
            },
        )
        .expect("save canonical declaration");
        let memo = storage::list_canonical_memos(&database_path, "project-test")
            .expect("list canonical memos")
            .remove(0);

        let contexts = prepare_contexts(
            &session,
            &database_path,
            "project-test",
            vec![PromptContextRequest::CanonicalMemo {
                memo_id: memo.id.clone(),
                role: ContextRole::Reference,
            }],
        )
        .expect("resolve memo context");
        assert_eq!(contexts.len(), 1);
        assert_eq!(contexts[0].source_id, memo.id);
        assert_eq!(contexts[0].content, "canonical fact");
        assert!(matches!(contexts[0].role, ContextRole::Reference));

        assert!(prepare_contexts(
            &session,
            &database_path,
            "another-project",
            vec![PromptContextRequest::CanonicalMemo {
                memo_id: contexts[0].source_id.clone(),
                role: ContextRole::Reference,
            }],
        )
        .is_err());
        assert!(prepare_contexts(
            &session,
            &database_path,
            "project-test",
            vec![PromptContextRequest::CanonicalMemo {
                memo_id: contexts[0].source_id.clone(),
                role: ContextRole::Negative,
            }],
        )
        .is_err());
        assert!(prepare_contexts(
            &session,
            &database_path,
            "project-test",
            vec![
                PromptContextRequest::CanonicalMemo {
                    memo_id: contexts[0].source_id.clone(),
                    role: ContextRole::Reference,
                },
                PromptContextRequest::CanonicalMemo {
                    memo_id: contexts[0].source_id.clone(),
                    role: ContextRole::Reference,
                },
            ],
        )
        .is_err());

        fs::remove_dir_all(root).expect("remove temporary project");
    }

    #[test]
    fn scanner_stops_when_the_candidate_limit_is_reached() {
        let root = temporary_project();
        fs::write(root.join("one.md"), "one").expect("write first markdown");
        fs::write(root.join("two.md"), "two").expect("write second markdown");

        let session = build_session(
            root.clone(),
            ScanLimits {
                max_files: 1,
                max_total_mb: 200,
            },
            Vec::new(),
        )
        .expect("scan project");

        assert_eq!(session.scan.candidate_count, 1);
        assert_eq!(session.scan.markdown_files.len(), 1);
        assert!(session.scan.limit_reached);

        fs::remove_dir_all(root).expect("remove temporary project");
    }

    #[cfg(unix)]
    #[test]
    fn scanner_does_not_follow_symbolic_links() {
        use std::os::unix::fs::symlink;

        let root = temporary_project();
        let outside = temporary_project();
        fs::write(outside.join("outside.md"), "outside").expect("write outside markdown");
        symlink(&outside, root.join("linked-folder")).expect("create symbolic link");

        let session =
            build_session(root.clone(), ScanLimits::default(), Vec::new()).expect("scan project");

        assert!(session.scan.markdown_files.is_empty());
        assert!(!session
            .scan
            .directories
            .contains(&"linked-folder".to_string()));

        fs::remove_dir_all(root).expect("remove temporary project");
        fs::remove_dir_all(outside).expect("remove outside folder");
    }

    #[cfg(unix)]
    #[test]
    fn reading_also_rejects_a_symbolic_link_added_after_scanning() {
        use std::os::unix::fs::symlink;

        let root = temporary_project();
        let outside = temporary_project();
        fs::write(outside.join("outside.md"), "outside").expect("write outside markdown");
        fs::create_dir_all(root.join("nested")).expect("create nested folder");
        symlink(&outside, root.join("nested/linked-folder")).expect("create symbolic link");

        assert!(
            ensure_regular_file_without_symlink(&root, "nested/linked-folder/outside.md").is_err()
        );

        fs::remove_dir_all(root).expect("remove temporary project");
        fs::remove_dir_all(outside).expect("remove outside folder");
    }

    #[cfg(unix)]
    #[test]
    fn selected_project_root_cannot_be_replaced_by_a_symbolic_link() {
        use std::os::unix::fs::symlink;

        let root = temporary_project();
        fs::write(root.join("inside.md"), "inside").expect("write project file");
        let session =
            build_session(root.clone(), ScanLimits::default(), Vec::new()).expect("scan project");
        let moved_root = root.with_extension("selected-root-moved");
        let outside = temporary_project();
        fs::write(outside.join("inside.md"), "outside").expect("write outside file");

        fs::rename(&root, &moved_root).expect("move selected root");
        symlink(&outside, &root).expect("replace selected root with link");

        assert!(ensure_project_root_unchanged(&session).is_err());
        assert!(prepare_contexts(
            &session,
            &outside.join("unused.sqlite3"),
            "project-test",
            vec![PromptContextRequest::ProjectFile {
                relative_path: "inside.md".to_string(),
                role: ContextRole::Reference,
            }],
        )
        .is_err());
        assert_eq!(
            fs::read_to_string(outside.join("inside.md")).expect("read untouched outside file"),
            "outside"
        );

        fs::remove_file(&root).expect("remove replacement link");
        fs::rename(&moved_root, &root).expect("restore selected root");
        fs::remove_dir_all(root).expect("remove project");
        fs::remove_dir_all(outside).expect("remove outside folder");
    }

    #[test]
    fn relative_path_normalization_rejects_project_escape() {
        assert_eq!(
            normalize_relative_path("world/character.md").unwrap(),
            "world/character.md"
        );
        assert!(normalize_relative_path("../outside.md").is_err());
        assert!(normalize_relative_path("/outside.md").is_err());
    }

    #[test]
    fn editor_file_names_are_bounded_and_extensions_are_allowlisted() {
        assert_eq!(
            validate_editor_file_name("chapter-01", "md").as_deref(),
            Ok("chapter-01.md")
        );
        assert_eq!(
            validate_editor_file_name("設定", "txt").as_deref(),
            Ok("設定.txt")
        );
        assert!(validate_editor_file_name("../outside", "md").is_err());
        assert!(validate_editor_file_name(".hidden", "md").is_err());
        assert!(validate_editor_file_name("already.md", "md").is_err());
        assert!(validate_editor_file_name("invalid:name", "md").is_err());
        assert!(validate_editor_file_name("body", "html").is_err());
    }

    #[test]
    fn editor_load_and_atomic_save_keep_a_revision_boundary() {
        let root = temporary_project();
        let path = root.join("chapter.md");
        fs::write(&path, "first line\nsecond line").expect("write editor source");

        let opened = load_editor_file_from_root(&root, "chapter.md").expect("open editor file");
        assert_eq!(opened.line_count, 2);
        assert_eq!(opened.content, "first line\nsecond line");
        let old_revision = opened.revision;

        let root_identity = project_root_identity(&root).expect("project root identity");
        atomic_replace_editor_file(
            &root,
            &root_identity,
            &path,
            &old_revision,
            "rewritten\ntext\n".as_bytes(),
        )
        .expect("atomically replace editor file");
        let saved = load_editor_file_from_root(&root, "chapter.md").expect("reopen editor file");
        assert_eq!(saved.content, "rewritten\ntext\n");
        assert_eq!(saved.line_count, 3);
        assert_ne!(saved.revision, old_revision);

        fs::remove_dir_all(root).expect("remove temporary project");
    }

    #[test]
    fn editor_rechecks_revision_after_the_temporary_file_is_ready() {
        let root = temporary_project();
        let path = root.join("chapter.md");
        fs::write(&path, "original").expect("write editor source");
        let expected_revision = editor_revision(b"original");
        let root_identity = project_root_identity(&root).expect("project root identity");
        let prepared = prepare_editor_file_write(&path, b"workbench edit")
            .expect("prepare replacement before commit");
        let temporary_path = prepared.temporary_path.clone();

        fs::write(&path, "external edit").expect("simulate external editor change");
        let error =
            commit_prepared_editor_file(&root, &root_identity, &path, &expected_revision, prepared)
                .expect_err("external edit must win");

        assert!(error.contains("EDITOR_CONFLICT"));
        assert_eq!(
            fs::read_to_string(&path).expect("read external edit"),
            "external edit"
        );
        assert!(!temporary_path.exists());
        fs::remove_dir_all(root).expect("remove temporary project");
    }

    #[test]
    fn editor_generation_detects_an_atomic_external_replacement_during_read() {
        let root = temporary_project();
        let path = root.join("scene.md");
        let replacement = root.join("replacement.md");
        fs::write(&path, "original").expect("write original file");
        let opened = fs::File::open(&path).expect("open original generation");
        let opened_before = file_generation(&opened.metadata().expect("original metadata"));

        fs::write(&replacement, "external").expect("write external replacement");
        fs::rename(&replacement, &path).expect("atomically replace current path");

        let opened_after = file_generation(&opened.metadata().expect("opened metadata after swap"));
        let current_path = file_generation(&fs::symlink_metadata(&path).expect("current metadata"));
        assert!(opened_before != opened_after || opened_after != current_path);

        drop(opened);
        fs::remove_dir_all(root).expect("remove temporary project");
    }

    #[test]
    fn editor_rejects_non_utf8_and_files_over_five_megabytes() {
        let root = temporary_project();
        fs::write(root.join("binary.txt"), [0xff, 0xfe]).expect("write non utf8 file");
        fs::write(
            root.join("large.md"),
            vec![b'a'; EDITOR_MAX_FILE_BYTES.saturating_add(1)],
        )
        .expect("write oversized file");

        assert!(load_editor_file_from_root(&root, "binary.txt").is_err());
        assert!(load_editor_file_from_root(&root, "large.md").is_err());

        fs::remove_dir_all(root).expect("remove temporary project");
    }

    #[test]
    fn context_reads_are_bounded_by_current_aggregate_size() {
        let root = temporary_project();
        fs::write(root.join("one.md"), "one").expect("write first small context");
        fs::write(root.join("two.md"), "two").expect("write second small context");
        let session = build_session(
            root.clone(),
            ScanLimits {
                max_files: 10,
                max_total_mb: 1,
            },
            Vec::new(),
        )
        .expect("scan small contexts");

        fs::write(root.join("one.md"), vec![b'a'; 600_000]).expect("grow first context");
        fs::write(root.join("two.md"), vec![b'b'; 600_000]).expect("grow second context");
        assert!(prepare_contexts(
            &session,
            &root.join("unused.sqlite3"),
            "project-test",
            vec![
                PromptContextRequest::ProjectFile {
                    relative_path: "one.md".to_string(),
                    role: ContextRole::Reference,
                },
                PromptContextRequest::ProjectFile {
                    relative_path: "two.md".to_string(),
                    role: ContextRole::Reference,
                },
            ],
        )
        .is_err());

        fs::write(root.join("one.md"), vec![b'a'; 1_000_001])
            .expect("grow one context past the limit");
        assert!(prepare_contexts(
            &session,
            &root.join("unused.sqlite3"),
            "project-test",
            vec![PromptContextRequest::ProjectFile {
                relative_path: "one.md".to_string(),
                role: ContextRole::Reference,
            }],
        )
        .is_err());
        assert_eq!(
            read_file_limited(&root.join("two.md"), 600_000, "境界テスト")
                .expect("exact limit succeeds")
                .len(),
            600_000
        );

        fs::remove_dir_all(root).expect("remove temporary project");
    }

    #[test]
    fn prompt_pipeline_enforces_one_shot_switch_conversion_and_recovery_states() {
        let token = "prompt-once";
        let candidate = build_prompt_candidate_from_parts(
            String::new(),
            Vec::new(),
            "hello".to_string(),
            false,
            &[],
            ProviderTarget {
                provider_id: provider::LM_STUDIO_PROVIDER_ID.to_string(),
                provider: "LM Studio（LOCAL）".to_string(),
                model_id: "qwen-test".to_string(),
                model_name: "Qwen Test".to_string(),
                endpoint_label: "127.0.0.1:1234".to_string(),
                reasoning_label: "off".to_string(),
                max_output_tokens: 512,
                requires_api_key: false,
            },
            RomajiAssistMode::Off,
        );
        let draft = PromptDraft {
            token: token.to_string(),
            project_id: "project-test".to_string(),
            project_root: "/project-test".to_string(),
            thread_id: None,
            candidate,
            provider_history: Vec::new(),
            provider_workspace_id: None,
        };
        let draft_during_project_switch = draft.clone();
        let draft_for_pending = draft.clone();
        let draft_for_build = draft.clone();
        let mut pipeline = PromptPipelineState {
            draft: Some(PromptDraftState::Approved(draft)),
            ..PromptPipelineState::default()
        };

        let consumed = consume_approved_prompt(&mut pipeline, token)
            .expect("first dispatch consumes approval");
        assert_eq!(consumed.token, token);
        assert_eq!(pipeline.in_flight_token.as_deref(), Some(token));
        assert_eq!(
            pipeline_exit_block_reason(&pipeline),
            Some("provider_request")
        );
        assert!(pipeline.draft.is_none());
        assert!(consume_approved_prompt(&mut pipeline, token).is_err());

        let mut switching_pipeline = PromptPipelineState {
            draft: Some(PromptDraftState::Approved(draft_during_project_switch)),
            ..PromptPipelineState::default()
        };
        reserve_project_switch(&mut switching_pipeline).expect("reserve project switch");
        assert_eq!(
            pipeline_exit_block_reason(&switching_pipeline),
            Some("project_switch")
        );
        assert!(consume_approved_prompt(&mut switching_pipeline, token).is_err());
        assert!(ensure_pipeline_idle_for_new_candidate(&switching_pipeline).is_err());
        complete_project_switch(&mut switching_pipeline, true).expect("finish project switch");
        assert!(!switching_pipeline.project_switch_in_progress);
        assert!(switching_pipeline.draft.is_none());

        let mut conversion_pipeline = PromptPipelineState::default();
        reserve_romaji_conversion(&mut conversion_pipeline).expect("reserve conversion");
        assert_eq!(
            pipeline_exit_block_reason(&conversion_pipeline),
            Some("romaji_conversion")
        );
        assert!(reserve_romaji_conversion(&mut conversion_pipeline).is_err());
        assert!(reserve_project_switch(&mut conversion_pipeline).is_err());
        complete_romaji_conversion(&mut conversion_pipeline).expect("finish conversion");
        reserve_project_switch(&mut conversion_pipeline)
            .expect("project switch is available after conversion");
        complete_project_switch(&mut conversion_pipeline, false)
            .expect("finish project switch without replacing a Project");

        let pending = CompletedExchange {
            recovery_id: "message-pending".to_string(),
            draft: draft_for_pending,
            thread_id: "thread-pending".to_string(),
            create_thread: true,
            message_id: "message-pending".to_string(),
            canonical_memo_id: None,
            created_at_unix: 1,
            contexts_json: "[]".to_string(),
            history_message_ids_json: "[]".to_string(),
            provider_response: ProviderResponse {
                provider: "LM Studio（LOCAL）".to_string(),
                response_id: None,
                model_id: "qwen-test".to_string(),
                response_text: "response".to_string(),
                finish_reason: Some("stop".to_string()),
                input_tokens: Some(1),
                output_tokens: Some(1),
                reasoning_tokens: Some(0),
                total_tokens: Some(2),
            },
            storage_error: Some("disk full".to_string()),
        };
        let mut recovery_pipeline = PromptPipelineState {
            in_flight_token: Some(token.to_string()),
            ..PromptPipelineState::default()
        };
        store_pending_exchange_in_pipeline(&mut recovery_pipeline, token, pending.clone())
            .expect("store provider result without resending");
        assert_eq!(
            pipeline_exit_block_reason(&recovery_pipeline),
            Some("pending_exchange")
        );
        assert!(recovery_pipeline.in_flight_token.is_none());
        assert!(reserve_project_switch(&mut recovery_pipeline).is_err());
        begin_pending_exchange_recovery_in_pipeline(&mut recovery_pipeline, &pending.recovery_id)
            .expect("begin save-only recovery");
        assert!(
            discard_pending_exchange_in_pipeline(&mut recovery_pipeline, &pending.recovery_id)
                .is_err()
        );
        finish_pending_exchange_recovery_in_pipeline(
            &mut recovery_pipeline,
            &pending.recovery_id,
            false,
            Some("still locked"),
        )
        .expect("failed retry keeps pending response");
        assert_eq!(
            recovery_pipeline
                .pending_exchange
                .as_ref()
                .and_then(|exchange| exchange.storage_error.as_deref()),
            Some("still locked")
        );
        begin_pending_exchange_recovery_in_pipeline(&mut recovery_pipeline, &pending.recovery_id)
            .expect("retry save-only recovery");
        finish_pending_exchange_recovery_in_pipeline(
            &mut recovery_pipeline,
            &pending.recovery_id,
            true,
            None,
        )
        .expect("successful retry clears pending response");
        assert!(recovery_pipeline.pending_exchange.is_none());

        recovery_pipeline.in_flight_token = Some(token.to_string());
        store_pending_exchange_in_pipeline(&mut recovery_pipeline, token, pending.clone())
            .expect("store another pending response");
        discard_pending_exchange_in_pipeline(&mut recovery_pipeline, &pending.recovery_id)
            .expect("explicit discard clears pending response");
        assert!(recovery_pipeline.pending_exchange.is_none());

        let mut build_pipeline = PromptPipelineState::default();
        reserve_prompt_candidate_build(&mut build_pipeline).expect("reserve candidate build");
        assert_eq!(
            pipeline_exit_block_reason(&build_pipeline),
            Some("candidate_build")
        );
        assert!(reserve_project_switch(&mut build_pipeline).is_err());
        assert!(reserve_romaji_conversion(&mut build_pipeline).is_err());
        complete_prompt_candidate_build(&mut build_pipeline, Some(draft_for_build))
            .expect("candidate build publishes only its completed draft");
        assert!(matches!(
            build_pipeline.draft,
            Some(PromptDraftState::Draft(_))
        ));
        assert_eq!(
            pipeline_exit_block_reason(&PromptPipelineState::default()),
            None
        );
    }

    #[test]
    fn prompt_candidate_keeps_context_order_roles_and_visible_input() {
        let candidate = build_prompt_candidate_from_parts(
            "System rules".to_string(),
            vec![
                PreparedContext {
                    source_kind: ContextSourceKind::ProjectFile,
                    source_id: "world.md".to_string(),
                    relative_path: "world.md".to_string(),
                    file_name: "world.md".to_string(),
                    status: MarkdownStatus::Canonical,
                    role: ContextRole::Reference,
                    content: "World setting".to_string(),
                },
                PreparedContext {
                    source_kind: ContextSourceKind::ProjectFile,
                    source_id: "discarded.md".to_string(),
                    relative_path: "discarded.md".to_string(),
                    file_name: "discarded.md".to_string(),
                    status: MarkdownStatus::Rejected,
                    role: ContextRole::Negative,
                    content: "Avoid this".to_string(),
                },
                PreparedContext {
                    source_kind: ContextSourceKind::CanonicalMemo,
                    source_id: "canonical-1".to_string(),
                    relative_path: "正典宣言メモ / canonical-1".to_string(),
                    file_name: "正典宣言メモ".to_string(),
                    status: MarkdownStatus::Canonical,
                    role: ContextRole::Reference,
                    content: "New canonical fact".to_string(),
                },
            ],
            "Continue the scene".to_string(),
            true,
            &[],
            ProviderTarget {
                provider_id: provider::OPENAI_PROVIDER_ID.to_string(),
                provider: "OpenAI".to_string(),
                model_id: provider::OPENAI_MODEL_ID.to_string(),
                model_name: "GPT-5.6 Luna".to_string(),
                endpoint_label: "OpenAI API".to_string(),
                reasoning_label: "low".to_string(),
                max_output_tokens: 8192,
                requires_api_key: true,
            },
            RomajiAssistMode::Off,
        );

        let first = candidate.prompt_body.find("[Context 1]").unwrap();
        let second = candidate.prompt_body.find("[Context 2]").unwrap();
        let third = candidate.prompt_body.find("[Context 3]").unwrap();
        assert!(first < second && second < third);
        assert!(candidate.prompt_body.contains("Role: reference"));
        assert!(candidate.prompt_body.contains("Role: negative"));
        assert!(candidate.prompt_body.contains("File: world.md (world.md)"));
        assert!(candidate
            .prompt_body
            .contains("Canonical declaration memo: canonical-1"));
        assert!(candidate.prompt_body.contains("Canonical declaration: yes"));
        assert!(candidate.preview_text.starts_with("[System Prompt]"));
        assert!(!candidate.user_input_diff.has_changes);
        assert_eq!(
            candidate.user_input_diff.original,
            candidate.user_input_diff.sent
        );
        assert!(!candidate.romaji_assist.applied);
    }

    #[test]
    fn romaji_detector_accepts_verified_inputs_and_rejects_ambiguous_text() {
        assert!(is_likely_romaji_japanese(
            "ohayou gozaimasu.honnzituha,seitenn desune."
        ));
        assert!(is_likely_romaji_japanese(
            "sakuratoiu kyara no seikakuwo kangaeteimasu.akarukute,yasashii seikakudesu."
        ));
        assert!(is_likely_romaji_japanese(
            "konbanha.kyouha sigotode tukaremasita.sukosi hanasiwo kiite kuremasuka?"
        ));
        assert!(!is_likely_romaji_japanese(
            "This is a normal English sentence."
        ));
        assert!(!is_likely_romaji_japanese("今日は晴天ですね。"));
        assert!(!is_likely_romaji_japanese("xqvz ksjdf.zxcmn?"));
        assert!(!is_likely_romaji_japanese("ohayou"));
        assert!(!is_likely_romaji_japanese(
            &"a".repeat(ROMAJI_DETECTION_MAX_BYTES + 1)
        ));
    }

    #[test]
    fn romaji_assist_is_visible_and_fixed_without_rewriting_user_input() {
        let user_input = "ohayou gozaimasu.honnzituha,seitenn desune.";
        let candidate = build_prompt_candidate_from_parts(
            "Project system prompt".to_string(),
            Vec::new(),
            user_input.to_string(),
            false,
            &[],
            ProviderTarget {
                provider_id: provider::LM_STUDIO_PROVIDER_ID.to_string(),
                provider: "LM Studio（LOCAL）".to_string(),
                model_id: "qwen/qwen3.5-9b".to_string(),
                model_name: "qwen/qwen3.5-9b".to_string(),
                endpoint_label: "LM Studio / 127.0.0.1".to_string(),
                reasoning_label: "off".to_string(),
                max_output_tokens: 8192,
                requires_api_key: false,
            },
            RomajiAssistMode::Auto,
        );

        assert!(candidate.romaji_assist.detected);
        assert!(candidate.romaji_assist.applied);
        assert!(candidate
            .system_prompt
            .starts_with("Project system prompt\n\n[Workbench Romaji conversation assist]"));
        assert!(candidate.preview_text.contains(ROMAJI_ASSIST_INSTRUCTION));
        assert_eq!(candidate.user_input, user_input);
        assert_eq!(candidate.user_input_diff.original, user_input);
        assert_eq!(candidate.user_input_diff.sent, user_input);
        assert!(!candidate.user_input_diff.has_changes);
    }

    #[test]
    fn romaji_assist_respects_force_on_and_off_modes() {
        let target = || ProviderTarget {
            provider_id: provider::OPENAI_PROVIDER_ID.to_string(),
            provider: "OpenAI".to_string(),
            model_id: provider::OPENAI_MODEL_ID.to_string(),
            model_name: "GPT-5.6 Luna".to_string(),
            endpoint_label: "OpenAI API".to_string(),
            reasoning_label: "low".to_string(),
            max_output_tokens: 8192,
            requires_api_key: true,
        };
        let forced = build_prompt_candidate_from_parts(
            String::new(),
            Vec::new(),
            "ambiguous input".to_string(),
            false,
            &[],
            target(),
            RomajiAssistMode::ForceOn,
        );
        let disabled = build_prompt_candidate_from_parts(
            String::new(),
            Vec::new(),
            "ohayou gozaimasu.honnzituha,seitenn desune.".to_string(),
            false,
            &[],
            target(),
            RomajiAssistMode::Off,
        );

        assert!(!forced.romaji_assist.detected);
        assert!(forced.romaji_assist.applied);
        assert_eq!(forced.system_prompt, ROMAJI_ASSIST_INSTRUCTION);
        assert!(disabled.romaji_assist.detected);
        assert!(!disabled.romaji_assist.applied);
        assert!(disabled.system_prompt.is_empty());
    }

    #[test]
    fn romaji_conversion_source_requires_nonempty_text_within_5000_characters() {
        assert!(validate_romaji_conversion_source("ohayou gozaimasu.").is_ok());
        assert!(validate_romaji_conversion_source(" \n\t").is_err());
        assert!(validate_romaji_conversion_source(&"a".repeat(5_000)).is_ok());
        assert!(validate_romaji_conversion_source(&"a".repeat(5_001)).is_err());
    }

    #[test]
    fn romaji_conversion_instruction_is_fixed_to_conversion_only() {
        assert!(ROMAJI_CONVERSION_INSTRUCTION.contains("内容への返答ではなく"));
        assert!(ROMAJI_CONVERSION_INSTRUCTION.contains("別の単語や自然そうな表現へ言い換えない"));
        assert!(ROMAJI_CONVERSION_INSTRUCTION.contains("honnzitu ha seitenn nari."));
        assert!(ROMAJI_CONVERSION_INSTRUCTION.contains("kyou no tyousi ha ikaga?"));
        assert!(ROMAJI_CONVERSION_INSTRUCTION.contains("変換後の本文だけ"));
        assert!(!ROMAJI_CONVERSION_INSTRUCTION.contains("Project"));
        assert!(!ROMAJI_CONVERSION_INSTRUCTION.contains("Thread"));
    }

    #[test]
    fn recreating_missing_project_settings_preserves_system_prompt() {
        let root = temporary_project();
        let data_directory = temporary_project();
        fs::write(root.join("source.md"), "source").expect("write markdown");

        let session = open_project_session(root.clone(), ScanLimits::default(), &data_directory)
            .expect("create project settings");
        let settings_directory = session
            .settings_directory
            .expect("project settings directory");
        let system_prompt_path = settings_directory.join(SYSTEM_PROMPT_FILE);
        fs::write(&system_prompt_path, "Keep this prompt").expect("write system prompt");
        fs::remove_file(settings_directory.join(PROJECT_SETTINGS_FILE))
            .expect("remove project settings only");

        open_project_session(root.clone(), ScanLimits::default(), &data_directory)
            .expect("recreate project settings");
        assert_eq!(
            fs::read_to_string(system_prompt_path).expect("read preserved system prompt"),
            "Keep this prompt"
        );

        fs::remove_dir_all(root).expect("remove temporary project");
        fs::remove_dir_all(data_directory).expect("remove temporary data directory");
    }

    #[test]
    fn unreadable_project_settings_are_not_overwritten() {
        let root = temporary_project();
        let data_directory = temporary_project();
        fs::write(root.join("source.md"), "source").expect("write markdown");

        let session = open_project_session(root.clone(), ScanLimits::default(), &data_directory)
            .expect("create project settings");
        let settings_path = session
            .settings_directory
            .expect("project settings directory")
            .join(PROJECT_SETTINGS_FILE);
        fs::write(&settings_path, "{ broken json").expect("break project settings");

        assert!(
            open_project_session(root.clone(), ScanLimits::default(), &data_directory).is_err()
        );
        assert_eq!(
            fs::read_to_string(settings_path).expect("read unchanged broken settings"),
            "{ broken json"
        );

        fs::remove_dir_all(root).expect("remove temporary project");
        fs::remove_dir_all(data_directory).expect("remove temporary data directory");
    }

    #[test]
    fn legacy_project_id_migrates_settings_history_and_canonical_memos() {
        let root = temporary_project();
        let data_directory = temporary_project();
        let legacy_id = legacy_project_id_for_root(&root);
        let expanded_id = project_id_for_root(&root);
        assert_ne!(legacy_id, expanded_id);
        let legacy_directory = project_settings_directory(&data_directory, &root, &legacy_id);
        fs::create_dir_all(&legacy_directory).expect("create legacy settings directory");
        save_project_settings(
            &legacy_directory,
            &ProjectSettings {
                project_id: legacy_id.clone(),
                root_path: root.to_string_lossy().to_string(),
                ..ProjectSettings::default()
            },
        )
        .expect("save legacy project settings");
        fs::write(
            legacy_directory.join(SYSTEM_PROMPT_FILE),
            "preserved system prompt",
        )
        .expect("write legacy system prompt");

        let database_path = data_directory.join(DATABASE_FILE);
        storage::initialize(&database_path).expect("initialize history database");
        storage::save_exchange(
            &database_path,
            SaveExchange {
                project_id: &legacy_id,
                project_root: &root.to_string_lossy(),
                thread_id: "thread-legacy",
                create_thread: true,
                message_id: "message-legacy",
                canonical_memo_id: Some("canonical-legacy"),
                created_at_unix: 1,
                original_user_input: "legacy canon",
                sent_user_input: "legacy canon",
                canonical_declaration: true,
                system_prompt: "",
                prompt_body: "prompt",
                final_prompt_preview: "preview",
                contexts_json: "[]",
                history_message_ids_json: "[]",
                provider: "LM Studio（LOCAL）",
                model_id: "qwen-test",
                provider_response_id: "response-legacy",
                response_text: "response",
                finish_reason: Some("stop"),
                input_tokens: Some(1),
                output_tokens: Some(1),
                reasoning_tokens: Some(0),
                total_tokens: Some(2),
            },
        )
        .expect("save legacy exchange");

        let migrated_directory =
            migrate_legacy_project_data(&data_directory, &root, &legacy_id, &expanded_id)
                .expect("migrate legacy project data");
        assert!(!legacy_directory.exists());
        assert!(migrated_directory.exists());
        let settings: ProjectSettings = read_json(
            &migrated_directory.join(PROJECT_SETTINGS_FILE),
            "migrated settings",
        )
        .expect("read migrated settings");
        assert_eq!(settings.project_id, expanded_id);
        assert_eq!(
            fs::read_to_string(migrated_directory.join(SYSTEM_PROMPT_FILE))
                .expect("read migrated system prompt"),
            "preserved system prompt"
        );
        assert_eq!(
            storage::list_threads(&database_path, &expanded_id)
                .expect("list migrated threads")
                .len(),
            1
        );
        assert_eq!(
            storage::list_canonical_memos(&database_path, &expanded_id)
                .expect("list migrated canonical memos")
                .len(),
            1
        );
        migrate_legacy_project_data(&data_directory, &root, &legacy_id, &expanded_id)
            .expect("repeat migration safely");

        fs::remove_dir_all(root).expect("remove temporary project");
        fs::remove_dir_all(data_directory).expect("remove temporary data directory");
    }

    #[test]
    fn legacy_project_migration_refuses_ambiguous_old_and_new_settings_directories() {
        let root = temporary_project();
        let data_directory = temporary_project();
        let legacy_id = legacy_project_id_for_root(&root);
        let expanded_id = project_id_for_root(&root);
        let root_path = root.to_string_lossy().to_string();
        let legacy_directory = project_settings_directory(&data_directory, &root, &legacy_id);
        let expanded_directory = project_settings_directory(&data_directory, &root, &expanded_id);
        fs::create_dir_all(&legacy_directory).expect("create legacy directory");
        fs::create_dir_all(&expanded_directory).expect("create expanded directory");
        save_project_settings(
            &legacy_directory,
            &ProjectSettings {
                project_id: legacy_id.clone(),
                root_path: root_path.clone(),
                ..ProjectSettings::default()
            },
        )
        .expect("save legacy settings");
        save_project_settings(
            &expanded_directory,
            &ProjectSettings {
                project_id: expanded_id.clone(),
                root_path,
                ..ProjectSettings::default()
            },
        )
        .expect("save expanded settings");

        assert!(
            migrate_legacy_project_data(&data_directory, &root, &legacy_id, &expanded_id).is_err()
        );
        assert!(legacy_directory.exists());
        assert!(expanded_directory.exists());

        fs::remove_dir_all(root).expect("remove temporary project");
        fs::remove_dir_all(data_directory).expect("remove temporary data directory");
    }

    #[test]
    fn export_file_name_removes_path_and_platform_separators() {
        assert_eq!(
            safe_export_file_name("  chapter/one: draft?  "),
            "chapter_one_ draft_"
        );
        assert_eq!(safe_export_file_name("..."), "f-Workbench-Thread");
    }
}

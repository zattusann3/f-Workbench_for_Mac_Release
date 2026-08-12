export type ContextRole = "reference" | "negative";
export type MarkdownStatus = "canonical" | "noncanonical" | "unreviewed" | "rejected" | "unclassified";

export interface ScanLimits {
  max_files: number;
  max_total_mb: number;
}

export interface FileEntry {
  relative_path: string;
  file_name: string;
  size_bytes: number;
  status: MarkdownStatus;
}

export interface ProjectScan {
  root_path: string;
  project_name: string;
  markdown_files: FileEntry[];
  image_files: FileEntry[];
  directories: string[];
  excluded_folders: string[];
  candidate_count: number;
  total_size_bytes: number;
  limit_reached: boolean;
  skipped_unreadable_count: number;
  limits: ScanLimits;
}

export interface MarkdownContent {
  relative_path: string;
  content: string;
}

export interface EditorFile {
  relative_path: string;
  file_name: string;
  content: string;
  revision: string;
  size_bytes: number;
  line_count: number;
}

export interface EditorCreateResult {
  file: EditorFile;
  project: ProjectScan;
}

export interface ImagePreview {
  relative_path: string;
  data_url: string;
  source_width: number;
  source_height: number;
  preview_width: number;
  preview_height: number;
}

export interface SelectedContext {
  sourceKind: "project_file" | "canonical_memo";
  sourceId: string;
  relativePath: string;
  fileName: string;
  sizeBytes: number;
  content: string;
  role: ContextRole;
  status: MarkdownStatus;
}

export interface StartupProject {
  limits: ScanLimits;
  project: ProjectScan | null;
  notice: string | null;
}

export interface PreparedContext {
  source_kind: "project_file" | "canonical_memo";
  source_id: string;
  relative_path: string;
  file_name: string;
  status: MarkdownStatus;
  role: ContextRole;
  content: string;
}

export interface PromptCandidate {
  system_prompt: string;
  contexts: PreparedContext[];
  conversation_history: Array<{
    turn: number;
    message_id: string;
    user_prompt: string;
    assistant_response: string;
  }>;
  user_input: string;
  canonical_declaration: boolean;
  user_input_diff: {
    original: string;
    sent: string;
    has_changes: boolean;
  };
  prompt_body: string;
  preview_text: string;
  provider_target: ProviderTarget;
  romaji_assist: {
    mode: RomajiAssistMode;
    detected: boolean;
    applied: boolean;
    instruction: string | null;
  };
}

export type RomajiAssistMode = "auto" | "force_on" | "off";

export interface PromptDraftResponse {
  token: string;
  candidate: PromptCandidate;
}

export interface ModelSummary {
  id: string;
  created: number | null;
  owned_by: string | null;
}

export interface ModelCacheStatus {
  provider: string;
  fetched_at_unix: number | null;
  expires_at_unix: number | null;
  expired: boolean;
  cache_days: number;
  models: ModelSummary[];
}

export interface LocalModelSummary {
  id: string;
  display_name: string;
  quantization: string | null;
  size_bytes: number;
  context_length: number | null;
  reasoning_options: string[];
}

export interface LocalProviderStatus {
  available: boolean;
  provider: string;
  endpoint: string;
  models: LocalModelSummary[];
  notice: string | null;
}

export interface QwenWorkspaceStatus {
  workspace_id: string | null;
  region: string;
  endpoint_preview: string | null;
  configured: boolean;
}

export interface ThreadSummary {
  id: string;
  title: string;
  created_at_unix: number;
  updated_at_unix: number;
  message_count: number;
}

export interface MessageSnapshot {
  id: string;
  included_in_context: boolean;
  created_at_unix: number;
  original_user_input: string;
  sent_user_input: string;
  canonical_declaration: boolean;
  system_prompt: string;
  prompt_body: string;
  final_prompt_preview: string;
  contexts: PreparedContext[];
  provider: string;
  model_id: string;
  provider_response_id: string;
  response_text: string;
  finish_reason: string | null;
  input_tokens: number | null;
  output_tokens: number | null;
  reasoning_tokens: number | null;
  total_tokens: number | null;
  history_message_ids: string[];
}

export interface ThreadDetail {
  id: string;
  title: string;
  created_at_unix: number;
  updated_at_unix: number;
  messages: MessageSnapshot[];
}

export interface HeldText {
  content: string;
  originalContent: string;
  sourceThreadId: string;
  sourceThreadTitle: string;
  sourceMessageId: string;
  sourceTurn: number;
  provider: string;
  modelId: string;
}

export type EditorWorkspaceView = "document" | "diff" | "held_text";

export interface ProviderTarget {
  provider_id: string;
  provider: string;
  model_id: string;
  model_name: string;
  endpoint_label: string;
  reasoning_label: string;
  max_output_tokens: number;
  requires_api_key: boolean;
}

export interface JoyoValidation {
  valid: boolean;
  unsupported_kanji: string[];
}

export interface RomajiConversionResult {
  candidate_text: string;
  provider_target: ProviderTarget;
  provider_response: SendResult["provider_response"];
  joyo_validation: JoyoValidation;
}

export interface CanonicalMemo {
  id: string;
  user_input: string;
  declared_at_unix: number;
  source_thread_id: string;
  source_message_id: string;
  source_thread_deleted: boolean;
}

export interface SendResult {
  project_root: string;
  thread: ThreadDetail | null;
  provider_response: {
    provider: string;
    response_id: string | null;
    model_id: string;
    response_text: string;
    finish_reason: string | null;
    input_tokens: number | null;
    output_tokens: number | null;
    reasoning_tokens: number | null;
    total_tokens: number | null;
  };
  snapshot_saved: boolean;
  recovery_id: string | null;
  storage_error: string | null;
}

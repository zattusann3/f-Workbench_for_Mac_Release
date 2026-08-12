import {
  BookOpen,
  CheckCircle2,
  ClipboardCheck,
  Copy,
  Cpu,
  Database,
  Download,
  Edit3,
  Eye,
  EyeOff,
  KeyRound,
  LoaderCircle,
  MessageSquareText,
  Pin,
  Plus,
  RefreshCw,
  Save,
  Search,
  Send,
  TextSelect,
  Trash2,
  X,
} from "lucide-react";
import { useEffect, useMemo, useState, type FormEvent } from "react";

import { isSendableOpenAiModel, SENDABLE_OPENAI_MODELS } from "../lib/openaiModels";
import { isSendableXaiModel, SENDABLE_XAI_MODELS } from "../lib/xaiModels";
import { ALIBABA_MODEL_STUDIO_PROVIDER_ID, SENDABLE_QWEN_MODELS } from "../lib/qwenModels";
import { GOOGLE_GEMINI_PROVIDER_ID, isSendableGeminiModel, SENDABLE_GEMINI_MODELS } from "../lib/geminiModels";
import { ANTHROPIC_CLAUDE_PROVIDER_ID, isSendableAnthropicModel, SENDABLE_ANTHROPIC_MODELS } from "../lib/anthropicModels";
import type { CanonicalMemo, HeldText, LocalProviderStatus, MessageSnapshot, ModelCacheStatus, QwenWorkspaceStatus, ThreadDetail, ThreadSummary } from "../types";
import { Badge } from "./ui/badge";
import { Button } from "./ui/button";
import { Card } from "./ui/card";

function dateTime(unix: number | null) {
  if (unix === null) return "未取得";
  return new Intl.DateTimeFormat("ja-JP", {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(unix * 1000));
}

function modelSize(bytes: number) {
  return `${(bytes / 1_000_000_000).toFixed(1)} GB`;
}

type CredentialProvider = "openai" | "xai" | "alibaba_model_studio" | "google_gemini" | "anthropic_claude";

function providerLabel(providerId: CredentialProvider) {
  if (providerId === "xai") return "xAI";
  if (providerId === ALIBABA_MODEL_STUDIO_PROVIDER_ID) return "Alibaba Cloud Model Studio";
  if (providerId === GOOGLE_GEMINI_PROVIDER_ID) return "Google Gemini";
  if (providerId === ANTHROPIC_CLAUDE_PROVIDER_ID) return "Anthropic Claude";
  return "OpenAI";
}

interface ProviderAndThreadsProps {
  apiKeySaved: Record<string, boolean>;
  modelCaches: Record<string, ModelCacheStatus | null>;
  localProvider: LocalProviderStatus | null;
  qwenWorkspace: QwenWorkspaceStatus | null;
  selectedProvider: string;
  selectedModelId: string;
  threads: ThreadSummary[];
  activeThread: ThreadDetail | null;
  focusedMessageId: string | null;
  canonicalMemos: CanonicalMemo[];
  threadSearchQuery: string;
  busy: string | null;
  hasHeldText: boolean;
  onSaveApiKey: (providerId: string, value: string) => Promise<boolean>;
  onDeleteApiKey: (providerId: string) => void;
  onRefreshModels: (providerId: string) => void;
  onSetCacheDays: (providerId: string, days: number) => void;
  onRefreshLocalProvider: () => void;
  onSaveQwenWorkspaceId: (workspaceId: string) => Promise<boolean>;
  onSelectProvider: (providerId: string) => void;
  onSelectModel: (modelId: string) => void;
  onSelectThread: (threadId: string | null) => void;
  onDeleteThread: (threadId: string) => void;
  onSearchThreads: (query: string) => void;
  onRenameThread: (threadId: string, title: string) => Promise<string | null>;
  onExportThread: (threadId: string) => void;
  onToggleMessageContext: (threadId: string, messageId: string, included: boolean) => void;
  onOpenCanonicalMemoSource: (memo: CanonicalMemo) => void;
  onAddCanonicalMemoContext: (memo: CanonicalMemo) => void;
  onHoldAssistantResponse: (candidate: HeldText) => boolean;
  onOpenDataDirectory: () => void;
}

export function ProviderAndThreads({
  apiKeySaved,
  modelCaches,
  localProvider,
  qwenWorkspace,
  selectedProvider,
  selectedModelId,
  threads,
  activeThread,
  focusedMessageId,
  canonicalMemos,
  threadSearchQuery,
  busy,
  hasHeldText,
  onSaveApiKey,
  onDeleteApiKey,
  onRefreshModels,
  onSetCacheDays,
  onRefreshLocalProvider,
  onSaveQwenWorkspaceId,
  onSelectProvider,
  onSelectModel,
  onSelectThread,
  onDeleteThread,
  onSearchThreads,
  onRenameThread,
  onExportThread,
  onToggleMessageContext,
  onOpenCanonicalMemoSource,
  onAddCanonicalMemoContext,
  onHoldAssistantResponse,
  onOpenDataDirectory,
}: ProviderAndThreadsProps) {
  const [credentialProvider, setCredentialProvider] = useState<CredentialProvider>("openai");
  const [apiKey, setApiKey] = useState("");
  const [modelFilter, setModelFilter] = useState("");
  const [cacheDays, setCacheDays] = useState("7");
  const [workspaceDraft, setWorkspaceDraft] = useState(qwenWorkspace?.workspace_id ?? "");
  const [threadSearch, setThreadSearch] = useState(threadSearchQuery);
  const [editingTitle, setEditingTitle] = useState(false);
  const [titleDraft, setTitleDraft] = useState(activeThread?.title ?? "");
  const [titleError, setTitleError] = useState<string | null>(null);
  const [composingTitle, setComposingTitle] = useState(false);
  const [selectedMemoId, setSelectedMemoId] = useState<string | null>(null);
  const [copyFeedback, setCopyFeedback] = useState<{ messageId: string; success: boolean; text: string } | null>(null);
  const [pendingHoldMessageId, setPendingHoldMessageId] = useState<string | null>(null);
  const modelCache = modelCaches[credentialProvider] ?? null;
  const credentialLabel = providerLabel(credentialProvider);
  const credentialSaved = Boolean(apiKeySaved[credentialProvider]);
  useEffect(() => {
    if (modelCache) setCacheDays(String(modelCache.cache_days));
  }, [credentialProvider, modelCache]);
  useEffect(() => {
    setApiKey("");
    setModelFilter("");
  }, [credentialProvider]);
  useEffect(() => {
    if (selectedProvider === "openai" || selectedProvider === "xai" || selectedProvider === ALIBABA_MODEL_STUDIO_PROVIDER_ID || selectedProvider === GOOGLE_GEMINI_PROVIDER_ID || selectedProvider === ANTHROPIC_CLAUDE_PROVIDER_ID) {
      setCredentialProvider(selectedProvider as CredentialProvider);
    }
  }, [selectedProvider]);
  useEffect(() => setWorkspaceDraft(qwenWorkspace?.workspace_id ?? ""), [qwenWorkspace?.workspace_id]);
  useEffect(() => setThreadSearch(threadSearchQuery), [threadSearchQuery]);
  useEffect(() => {
    setEditingTitle(false);
    setTitleDraft(activeThread?.title ?? "");
    setTitleError(null);
    setComposingTitle(false);
    setCopyFeedback(null);
    setPendingHoldMessageId(null);
  }, [activeThread?.id, activeThread?.title]);
  useEffect(() => {
    if (!hasHeldText) setPendingHoldMessageId(null);
  }, [hasHeldText]);
  useEffect(() => {
    if (!focusedMessageId) return;
    const frame = window.requestAnimationFrame(() => {
      document.getElementById(`message-${focusedMessageId}`)?.scrollIntoView({
        behavior: "smooth",
        block: "center",
      });
    });
    return () => window.cancelAnimationFrame(frame);
  }, [activeThread?.id, focusedMessageId]);
  const visibleModels = useMemo(() => {
    const filter = modelFilter.trim().toLocaleLowerCase();
    return (modelCache?.models ?? []).filter((model) =>
      filter ? model.id.toLocaleLowerCase().includes(filter) : true,
    );
  }, [modelCache, modelFilter]);
  const selectedLocalModel = localProvider?.models.find((model) => model.id === selectedModelId);
  const selectedOpenAiModel = SENDABLE_OPENAI_MODELS.find((model) => model.id === selectedModelId);
  const selectedXaiModel = SENDABLE_XAI_MODELS.find((model) => model.id === selectedModelId);
  const selectedQwenModel = SENDABLE_QWEN_MODELS.find((model) => model.id === selectedModelId);
  const selectedGeminiModel = SENDABLE_GEMINI_MODELS.find((model) => model.id === selectedModelId);
  const selectedAnthropicModel = SENDABLE_ANTHROPIC_MODELS.find((model) => model.id === selectedModelId);
  const selectedMemo = canonicalMemos.find((memo) => memo.id === selectedMemoId) ?? null;

  async function submitThreadTitle(event?: FormEvent) {
    event?.preventDefault();
    if (!activeThread || !titleDraft.trim() || composingTitle) return;
    setTitleError(null);
    const renameError = await onRenameThread(activeThread.id, titleDraft);
    if (renameError) {
      setTitleError(renameError);
    } else {
      setEditingTitle(false);
    }
  }

  async function writeAssistantTextToClipboard(messageId: string, text: string, label: string) {
    if (!text) {
      setCopyFeedback({ messageId, success: false, text: "コピーできるAssistant応答本文がありません。" });
      return;
    }
    if (!navigator.clipboard?.writeText) {
      setCopyFeedback({
        messageId,
        success: false,
        text: "この環境ではクリップボードへ書き込めません。文章を選択してCommand+Cを利用してください。",
      });
      return;
    }
    try {
      await navigator.clipboard.writeText(text);
      setCopyFeedback({ messageId, success: true, text: `${label}をコピーしました。Snapshotは変更していません。` });
    } catch {
      setCopyFeedback({
        messageId,
        success: false,
        text: "クリップボードへ書き込めませんでした。macOSの権限を確認するか、Command+Cを利用してください。",
      });
    }
  }

  async function copySelectedAssistantText(messageId: string) {
    const response = document.getElementById(`assistant-response-${messageId}`);
    const selection = window.getSelection();
    if (!response || !selection || selection.rangeCount !== 1 || selection.isCollapsed) {
      setCopyFeedback({ messageId, success: false, text: "このAssistant応答内で、コピーする文章を先に選択してください。" });
      return;
    }
    const range = selection.getRangeAt(0);
    if (!response.contains(range.startContainer) || !response.contains(range.endContainer)) {
      setCopyFeedback({
        messageId,
        success: false,
        text: "別ターンや送信Snapshotをまたぐ選択はコピーしません。一つのAssistant応答内だけを選択してください。",
      });
      return;
    }
    const selectedText = range.toString();
    if (!selectedText) {
      setCopyFeedback({ messageId, success: false, text: "コピーする文章が選択されていません。" });
      return;
    }
    await writeAssistantTextToClipboard(messageId, selectedText, "選択した文章");
  }

  function holdAssistantMessage(message: MessageSnapshot, turn: number) {
    if (!activeThread) return;
    const held = onHoldAssistantResponse({
      content: message.response_text,
      originalContent: message.response_text,
      sourceThreadId: activeThread.id,
      sourceThreadTitle: activeThread.title,
      sourceMessageId: message.id,
      sourceTurn: turn,
      provider: message.provider,
      modelId: message.model_id,
    });
    if (held) setPendingHoldMessageId(null);
  }

  return (
    <section id="provider-and-threads" className="mb-5 grid gap-5 lg:grid-cols-[minmax(320px,0.8fr)_minmax(0,1.2fr)]">
      <div className="space-y-5">
        <Card className="overflow-hidden">
          <div className="border-b border-stone-100 px-5 py-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-2"><Cpu className="text-moss" size={17} /><h2 className="text-sm font-semibold">送信先Provider / Model</h2></div>
              <Badge className={selectedProvider === "lm_studio" ? "bg-[#e5f1ea] text-moss" : ""}>{selectedProvider === "lm_studio" ? "LOCAL" : "REMOTE"}</Badge>
            </div>
            <p className="mt-1 text-xs leading-5 text-stone-500">切り替えると以前の承認は無効になります。LOCALはこのMacの127.0.0.1だけへ接続します。</p>
          </div>
          <div className="space-y-3 p-4">
            <label className="grid gap-1 text-xs font-medium text-stone-600">Provider
              <select id="provider-select" value={selectedProvider} onChange={(event) => onSelectProvider(event.target.value)} className="rounded-xl border border-stone-200 bg-white px-3 py-2.5 text-sm outline-none focus:border-moss">
                <option value="openai">OpenAI（REMOTE）</option>
                <option value="xai">xAI（REMOTE・有料）</option>
                <option value={ALIBABA_MODEL_STUDIO_PROVIDER_ID}>Alibaba Cloud / Qwen（REMOTE・料金要確認）</option>
                <option value={GOOGLE_GEMINI_PROVIDER_ID}>Google Gemini（REMOTE・契約条件要確認）</option>
                <option value={ANTHROPIC_CLAUDE_PROVIDER_ID}>Anthropic Claude（REMOTE・従量課金）</option>
                <option value="lm_studio">LM Studio（LOCAL）</option>
              </select>
            </label>
            <label className="grid gap-1 text-xs font-medium text-stone-600">Model
              <select value={selectedModelId} onChange={(event) => onSelectModel(event.target.value)} disabled={selectedProvider === "lm_studio" && (localProvider?.models.length ?? 0) === 0} className="rounded-xl border border-stone-200 bg-white px-3 py-2.5 text-sm outline-none disabled:bg-stone-100 focus:border-moss">
                {selectedProvider === "openai" ? (
                  SENDABLE_OPENAI_MODELS.map((model) => (
                    <option key={model.id} value={model.id}>{model.name} · {model.role}</option>
                  ))
                ) : selectedProvider === "xai" ? (
                  SENDABLE_XAI_MODELS.map((model) => (
                    <option key={model.id} value={model.id}>{model.name} · {model.role}</option>
                  ))
                ) : selectedProvider === ALIBABA_MODEL_STUDIO_PROVIDER_ID ? (
                  SENDABLE_QWEN_MODELS.map((model) => (
                    <option key={model.id} value={model.id}>{model.name} · {model.role}</option>
                  ))
                ) : selectedProvider === GOOGLE_GEMINI_PROVIDER_ID ? (
                  SENDABLE_GEMINI_MODELS.map((model) => (
                    <option key={model.id} value={model.id}>{model.name} · {model.role}</option>
                  ))
                ) : selectedProvider === ANTHROPIC_CLAUDE_PROVIDER_ID ? (
                  SENDABLE_ANTHROPIC_MODELS.map((model) => (
                    <option key={model.id} value={model.id}>{model.name} · {model.role}</option>
                  ))
                ) : (
                  <>
                    {(localProvider?.models.length ?? 0) === 0 && <option value="">ロード済みLLMなし</option>}
                    {(localProvider?.models ?? []).map((model) => <option key={model.id} value={model.id}>{model.display_name} · {model.quantization ?? "量子化不明"}</option>)}
                  </>
                )}
              </select>
            </label>
            {selectedProvider === "lm_studio" && (
              <div className="rounded-xl border border-[#dce8df] bg-[#f8faf8] p-3 text-xs leading-5 text-stone-600">
                <div className="flex flex-wrap items-center justify-between gap-2"><span>接続先: <span className="font-mono">127.0.0.1:1234</span></span><Badge className={localProvider?.available ? "bg-[#e5f1ea] text-moss" : "bg-amber-100 text-amber-900"}>{localProvider?.available ? "Server接続済み" : "未接続"}</Badge></div>
                {selectedLocalModel && <p className="mt-2">{modelSize(selectedLocalModel.size_bytes)} · Context {selectedLocalModel.context_length ?? "不明"} · Reasoning off · 最大出力512 Token</p>}
                {localProvider?.notice && <p className="mt-2">{localProvider.notice}</p>}
                <p className="mt-2">Portの応答だけではLM Studio本人かは証明できません。送信前に、自分でLM Studioを起動したことを確認してください。</p>
              </div>
            )}
            {selectedProvider === "openai" && selectedOpenAiModel && (
              <div className="rounded-xl border border-[#eadfc9] bg-[#fffaf0] p-3 text-xs leading-5 text-stone-600">
                <p><span className="font-medium text-stone-800">{selectedOpenAiModel.name}</span> · {selectedOpenAiModel.role}</p>
                <p className="mt-1">Reasoning low · 最大出力8,192 Token · 料金の確定値はOpenAI APIダッシュボードで確認します。</p>
              </div>
            )}
            {selectedProvider === "xai" && selectedXaiModel && (
              <div className="rounded-xl border border-[#eadfc9] bg-[#fffaf0] p-3 text-xs leading-5 text-stone-600">
                <p><span className="font-medium text-stone-800">{selectedXaiModel.name}</span> · 有料・手動選択</p>
                <p className="mt-1">Reasoning none · 最大出力512 Token · Tool／検索／画像入力なし · Provider保存要求なし（store=false）。確定料金はxAI Consoleで確認します。</p>
              </div>
            )}
            {selectedProvider === ALIBABA_MODEL_STUDIO_PROVIDER_ID && selectedQwenModel && (
              <div className="rounded-xl border border-[#eadfc9] bg-[#fffaf0] p-3 text-xs leading-5 text-stone-600">
                <p><span className="font-medium text-stone-800">{selectedQwenModel.name}</span> · Alibaba Cloud Model Studio · Japan (Tokyo)</p>
                <p className="mt-1">Thinking off · 最大出力512 Token · Tool／検索／画像入力なし。東京利用は従量課金の可能性があります。無料枠・停止設定・確定料金は送信前後にAlibaba Cloud Consoleで確認してください。</p>
              </div>
            )}
            {selectedProvider === GOOGLE_GEMINI_PROVIDER_ID && selectedGeminiModel && (
              <div className="rounded-xl border border-amber-300 bg-amber-50 p-3 text-xs leading-5 text-stone-700">
                <p><span className="font-medium text-stone-900">{selectedGeminiModel.name}</span> · Gemini Developer API</p>
                <p className="mt-1">Reasoning minimal · 最大出力512 Token · Tool／検索／画像／音声なし。無料枠では送信内容がGoogle製品改善に利用される条件です。機密資料・正典資料を含む場合は送信内容を確認してください。</p>
              </div>
            )}
            {selectedProvider === ANTHROPIC_CLAUDE_PROVIDER_ID && selectedAnthropicModel && (
              <div className="rounded-xl border border-rose-300 bg-rose-50 p-3 text-xs leading-5 text-stone-700">
                <p><span className="font-medium text-stone-900">{selectedAnthropicModel.name}</span> · 固定Snapshot · 手動選択</p>
                <p className="mt-1">Thinking off · 最大出力2,048 Token · Tool／検索／画像／Prompt Cacheなし · 自動再試行なし。入力Contextも従量課金対象です。残高・確定料金・自動補充はClaude Consoleで確認してください。</p>
              </div>
            )}
            <div className="flex flex-wrap gap-2">
              {selectedProvider === "lm_studio" && <Button variant="secondary" size="sm" disabled={busy === "local-models"} onClick={onRefreshLocalProvider}>{busy === "local-models" ? <LoaderCircle className="animate-spin" size={14} /> : <RefreshCw size={14} />}ロード状態を再確認</Button>}
            </div>
          </div>
        </Card>

        <Card className="overflow-hidden">
          <div className="border-b border-stone-100 px-5 py-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-2"><KeyRound className="text-moss" size={17} /><h2 className="text-sm font-semibold">Provider認証設定</h2></div>
              <Badge className={credentialSaved ? "bg-[#e5f1ea] text-moss" : ""}>{credentialSaved ? "Keychainに保存済み" : "未設定"}</Badge>
            </div>
            <p className="mt-1 text-xs leading-5 text-stone-500">APIキー本文は保存後すぐUIから消し、設定JSON・SQLite・ログには残しません。</p>
          </div>
          <div className="space-y-3 p-4">
            <label className="grid gap-1 text-xs font-medium text-stone-600">Provider
              <select value={credentialProvider} onChange={(event) => setCredentialProvider(event.target.value as CredentialProvider)} className="rounded-xl border border-stone-200 bg-white px-3 py-2.5 text-sm outline-none focus:border-moss">
                <option value="openai">OpenAI</option>
                <option value="xai">xAI</option>
                <option value={ALIBABA_MODEL_STUDIO_PROVIDER_ID}>Alibaba Cloud Model Studio</option>
                <option value={GOOGLE_GEMINI_PROVIDER_ID}>Google Gemini</option>
                <option value={ANTHROPIC_CLAUDE_PROVIDER_ID}>Anthropic Claude</option>
              </select>
            </label>
            {credentialProvider === ALIBABA_MODEL_STUDIO_PROVIDER_ID && (
              <div className="space-y-2 rounded-xl border border-[#dce8df] bg-[#f8faf8] p-3">
                <label className="grid gap-1 text-xs font-medium text-stone-600">東京Workspace ID
                  <input value={workspaceDraft} onChange={(event) => setWorkspaceDraft(event.target.value)} spellCheck={false} placeholder="Consoleに表示されたWorkspace ID（例: ws-...）" className="rounded-xl border border-stone-200 bg-white px-3 py-2.5 font-mono text-sm outline-none focus:border-moss" />
                </label>
                <div className="flex flex-wrap items-center gap-2">
                  <Button variant="secondary" size="sm" disabled={!workspaceDraft.trim() || busy === "qwen-workspace"} onClick={() => void onSaveQwenWorkspaceId(workspaceDraft)}>{busy === "qwen-workspace" ? <LoaderCircle className="animate-spin" size={14} /> : <Save size={14} />}Workspace IDを保存</Button>
                  <Badge className={qwenWorkspace?.configured ? "bg-[#e5f1ea] text-moss" : ""}>{qwenWorkspace?.configured ? "東京Workspace設定済み" : "未設定"}</Badge>
                </div>
                {qwenWorkspace?.endpoint_preview && <p className="break-all font-mono text-[11px] leading-5 text-stone-500">{qwenWorkspace.endpoint_preview}</p>}
                <p className="text-xs leading-5 text-stone-500">Workspace IDは秘密情報ではないため、見えるworkbench-settings.jsonへ保存します。`ws-...`／旧例の`llm-...`を含む安全なID文字だけを受け付け、東京の公式接続先を組み立てます。`sk-ws...`はAPIキーなのでここへ入れません。</p>
              </div>
            )}
            <label className="grid gap-1 text-xs font-medium text-stone-600">
              {credentialLabel} APIキー
              <input
                type="password"
                autoComplete="off"
                spellCheck={false}
                value={apiKey}
                onChange={(event) => setApiKey(event.target.value)}
                placeholder={credentialSaved ? "新しいキーで更新できます" : "Keychainへ保存するキーを入力"}
                className="rounded-xl border border-stone-200 bg-[#fcfbf8] px-3 py-2.5 text-sm outline-none focus:border-moss focus:ring-2 focus:ring-moss/15"
              />
            </label>
            <div className="flex flex-wrap gap-2">
              <Button
                size="sm"
                disabled={!apiKey.trim() || busy === "api-key"}
                onClick={() => void onSaveApiKey(credentialProvider, apiKey).then((saved) => saved && setApiKey(""))}
              >
                {busy === "api-key" ? <LoaderCircle className="animate-spin" size={14} /> : <KeyRound size={14} />}
                Keychainへ保存
              </Button>
              {credentialSaved && <Button variant="outline" size="sm" onClick={() => onDeleteApiKey(credentialProvider)}><Trash2 size={14} />Keychainから削除</Button>}
            </div>
          </div>
        </Card>

        <Card className="overflow-hidden">
          <div className="border-b border-stone-100 px-5 py-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-2"><Database className="text-moss" size={17} /><h2 className="text-sm font-semibold">{credentialLabel} Model一覧</h2></div>
              {modelCache?.expired && <Badge className="bg-amber-100 text-amber-900">期限切れ</Badge>}
            </div>
            <p className="mt-1 text-xs leading-5 text-stone-500">{credentialProvider === "openai" ? "GPT-5.6 Luna／Terra／Solだけ文章送信可。特殊用途Modelは表示のみです。" : credentialProvider === "xai" ? "初期xAI AdapterではGrok 4.3だけ文章送信可。ほかのModelは表示のみです。" : credentialProvider === ALIBABA_MODEL_STUDIO_PROVIDER_ID ? "初期Qwen AdapterはQwen 3.7 Plusだけを静的な許可リストで表示・送信します。" : credentialProvider === GOOGLE_GEMINI_PROVIDER_ID ? "初期Gemini AdapterではGemini 3.6 Flashだけ文章送信可。ほかのModelは表示のみです。" : "初期Claude Adapterでは固定SnapshotのClaude Haiku 4.5だけ文章送信可。Sonnet／Opusなどは表示のみです。"}</p>
          </div>
          {credentialProvider === ALIBABA_MODEL_STUDIO_PROVIDER_ID ? (
            <div className="space-y-3 p-4">
              <div className="flex items-center justify-between gap-3 rounded-xl border border-stone-200 bg-[#fcfbf8] px-3 py-3 text-xs">
                <span className="font-mono">qwen3.7-plus</span>
                <Badge className="shrink-0 bg-[#e5f1ea] text-moss">文章送信可</Badge>
              </div>
              <p className="text-xs leading-5 text-stone-500">公式のModel一覧取得URLを推測で追加しないため、最初は確認済みの1件だけを表示します。キャッシュや自動更新は行いません。</p>
              <Button variant="quiet" size="sm" onClick={onOpenDataDirectory}><Database size={14} />設定ファイルを直接確認する</Button>
            </div>
          ) : <div className="space-y-3 p-4">
            <div className="flex flex-wrap items-end gap-2">
              <label className="grid flex-1 gap-1 text-xs font-medium text-stone-600">絞り込み<input value={modelFilter} onChange={(event) => setModelFilter(event.target.value)} className="rounded-xl border border-stone-200 px-3 py-2 text-sm outline-none focus:border-moss" placeholder="モデル識別子" /></label>
              <label className="grid gap-1 text-xs font-medium text-stone-600">保存日数<span className="flex items-center rounded-xl border border-stone-200 px-2"><input type="number" min={1} value={cacheDays} onChange={(event) => setCacheDays(event.target.value)} className="w-14 py-2 text-sm outline-none" /><span className="text-xs text-stone-500">day</span></span></label>
              <Button variant="quiet" size="sm" onClick={() => onSetCacheDays(credentialProvider, Math.max(1, Number(cacheDays) || 1))}>適用</Button>
              <Button variant="secondary" size="sm" disabled={!credentialSaved || busy === "models"} onClick={() => onRefreshModels(credentialProvider)}>{busy === "models" ? <LoaderCircle className="animate-spin" size={14} /> : <RefreshCw size={14} />}一覧を更新</Button>
            </div>
            <p className="text-xs text-stone-500">取得: {dateTime(modelCache?.fetched_at_unix ?? null)} · 有効期間: {modelCache?.cache_days ?? 7} day</p>
            <div className="max-h-52 space-y-1 overflow-y-auto rounded-xl border border-stone-200 bg-[#fcfbf8] p-2">
              {visibleModels.length === 0 ? <p className="px-2 py-5 text-center text-xs text-stone-500">キャッシュはまだありません。APIキー設定後に「一覧を更新」してください。</p> : visibleModels.map((model) => {
                const sendable = credentialProvider === "openai" ? isSendableOpenAiModel(model.id) : credentialProvider === "xai" ? isSendableXaiModel(model.id) : credentialProvider === GOOGLE_GEMINI_PROVIDER_ID ? isSendableGeminiModel(model.id) : isSendableAnthropicModel(model.id);
                return (
                  <div key={model.id} className="flex items-center justify-between gap-3 rounded-lg px-2 py-2 text-xs hover:bg-white">
                    <span className="break-all font-mono">{model.id}</span>
                    <Badge className={sendable ? "shrink-0 bg-[#e5f1ea] text-moss" : "shrink-0"}>{sendable ? "文章送信可" : "表示のみ"}</Badge>
                  </div>
                );
              })}
            </div>
            <Button variant="quiet" size="sm" onClick={onOpenDataDirectory}><Database size={14} />キャッシュを直接確認する</Button>
          </div>}
        </Card>
      </div>

      <Card id="thread-panel" className="min-w-0 overflow-hidden">
        <div className="border-b border-stone-100 px-5 py-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2"><MessageSquareText className="text-moss" size={17} /><h2 className="text-sm font-semibold">ThreadとローカルSnapshot</h2></div>
            <Button variant="secondary" size="sm" onClick={() => onSelectThread(null)}><Send size={14} />新しいThread</Button>
          </div>
          <p className="mt-1 text-xs leading-5 text-stone-500">既存Threadでは、成功済みターンごとに今後の送信へ含める／含めないを選べます。Snapshotはどちらでも残ります。</p>
          <div className="mt-3 flex gap-2">
            <label className="flex min-w-0 flex-1 items-center gap-2 rounded-xl border border-stone-200 bg-stone-50 px-3 py-2 focus-within:border-moss focus-within:ring-2 focus-within:ring-moss/15"><Search className="shrink-0 text-stone-400" size={15} /><input id="thread-search-input" value={threadSearch} onChange={(event) => setThreadSearch(event.target.value)} onKeyDown={(event) => { if (event.key === "Enter") onSearchThreads(threadSearch); }} className="min-w-0 flex-1 bg-transparent text-sm outline-none" placeholder="Thread名・入力・Prompt・応答を検索" /></label>
            <Button variant="outline" size="sm" disabled={busy === "thread-search"} onClick={() => onSearchThreads(threadSearch)}>{busy === "thread-search" ? <LoaderCircle className="animate-spin" size={14} /> : <Search size={14} />}検索</Button>
            {threadSearchQuery && <Button variant="quiet" size="icon" aria-label="検索を解除" onClick={() => { setThreadSearch(""); onSearchThreads(""); }}><X size={15} /></Button>}
          </div>
          {threadSearchQuery && (
            <div className="mt-3 rounded-xl border border-[#cddfd2] bg-[#f4f8f5] p-3">
              <div className="flex items-center justify-between gap-3"><p className="text-xs font-semibold text-moss">「{threadSearchQuery}」の検索結果</p><Badge className="bg-white text-moss">{threads.length}件</Badge></div>
              <div className="mt-2 max-h-32 space-y-1 overflow-y-auto">
                {threads.length === 0 ? <p className="py-2 text-xs text-stone-500">一致するThreadはありません。</p> : threads.map((thread) => <button key={`search-${thread.id}`} onClick={() => onSelectThread(thread.id)} className="flex w-full items-center justify-between gap-3 rounded-lg bg-white px-3 py-2 text-left hover:bg-[#eaf2ed]"><span className="truncate text-sm font-medium">{thread.title}</span><span className="shrink-0 text-xs text-stone-500">{thread.message_count}ターン</span></button>)}
              </div>
            </div>
          )}
        </div>
        <div className="grid min-h-[570px] lg:grid-cols-[230px_minmax(0,1fr)]">
          <aside className="border-b border-stone-100 p-2 lg:border-b-0 lg:border-r">
            <p className="px-3 pb-2 pt-1 text-xs font-semibold text-stone-500">{threadSearchQuery ? `一致したThread（${threads.length}件）` : `Thread一覧（${threads.length}件）`}</p>
            {threads.length === 0 ? <p className="px-3 py-8 text-center text-xs leading-5 text-stone-500">{threadSearchQuery ? "該当するThreadはありません。検索語を変えてください。" : "送信に成功すると、ここへ最初のThreadが作られます。"}</p> : threads.map((thread) => (
              <button key={thread.id} onClick={() => onSelectThread(thread.id)} className={`mb-1 w-full rounded-xl px-3 py-3 text-left ${activeThread?.id === thread.id ? "bg-[#eaf2ed]" : "hover:bg-stone-50"}`}>
                <span className="block truncate text-sm font-medium">{thread.title}</span>
                <span className="mt-1 block text-xs text-stone-500">{thread.message_count}ターン · {dateTime(thread.updated_at_unix)}</span>
              </button>
            ))}
          </aside>
          <div className="min-w-0 p-4">
            {!activeThread ? (
              <div className="grid min-h-72 place-items-center text-center"><div><MessageSquareText className="mx-auto text-stone-300" size={34} /><h3 className="mt-3 text-sm font-semibold">新しいThreadとして送信します</h3><p className="mt-2 max-w-sm text-xs leading-5 text-stone-500">最初の送信が成功した時点で自動作成します。失敗した送信はThreadにもSnapshotにも残しません。</p></div></div>
            ) : (
              <div>
                {editingTitle ? (
                  <form onSubmit={(event) => void submitThreadTitle(event)} className="rounded-2xl border border-[#cddfd2] bg-[#f4f8f5] p-4">
                    <label className="block text-xs font-semibold text-moss" htmlFor="thread-title-editor">Thread名を変更</label>
                    <input id="thread-title-editor" autoFocus maxLength={120} value={titleDraft} onChange={(event) => { setTitleDraft(event.target.value); setTitleError(null); }} onCompositionStart={() => setComposingTitle(true)} onCompositionEnd={() => setComposingTitle(false)} onKeyDown={(event) => { if (event.key === "Escape") { setTitleDraft(activeThread.title); setTitleError(null); setEditingTitle(false); } }} className="mt-2 w-full rounded-xl border border-stone-200 bg-white px-4 py-3 text-base font-medium outline-none focus:border-moss focus:ring-2 focus:ring-moss/15" />
                    <div className="mt-2 flex flex-wrap items-center justify-between gap-3"><p className={`text-xs ${titleError ? "text-rose-700" : "text-stone-500"}`}>{titleError ?? "日本語変換を確定した後にもう一度Enter、または保存ボタンで確定します。"}</p><div className="flex gap-2"><Button type="button" variant="quiet" size="sm" onClick={() => { setTitleDraft(activeThread.title); setTitleError(null); setEditingTitle(false); }}><X size={14} />取り消す</Button><Button type="submit" size="sm" disabled={!titleDraft.trim() || composingTitle || busy === "thread-rename"}>{busy === "thread-rename" ? <LoaderCircle className="animate-spin" size={14} /> : <Save size={14} />}Thread名を保存</Button></div></div>
                  </form>
                ) : (
                  <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="min-w-0 flex-1"><div className="flex items-center gap-2"><h3 className="truncate text-base font-semibold">{activeThread.title}</h3><Button variant="quiet" size="icon" aria-label="Thread名を変更" onClick={() => { setTitleDraft(activeThread.title); setTitleError(null); setEditingTitle(true); }}><Edit3 size={14} /></Button></div><p className="mt-1 text-xs text-stone-500">{activeThread.messages.length}ターン中 {activeThread.messages.filter((message) => message.included_in_context).length}ターンを参照 · 作成 {dateTime(activeThread.created_at_unix)}</p></div>
                    <div className="flex flex-wrap gap-1"><Button variant="quiet" size="sm" disabled={busy === "thread-export"} onClick={() => onExportThread(activeThread.id)}>{busy === "thread-export" ? <LoaderCircle className="animate-spin" size={14} /> : <Download size={14} />}Markdown書き出し</Button><Button variant="quiet" size="sm" className="text-rose-700" onClick={() => onDeleteThread(activeThread.id)}><Trash2 size={14} />完全削除</Button></div>
                  </div>
                )}
                <div className="mt-4 max-h-[455px] space-y-4 overflow-y-auto pr-1">
                  {activeThread.messages.map((message, index) => (
                    <article id={`message-${message.id}`} key={message.id} className={`rounded-2xl border p-4 transition ${focusedMessageId === message.id ? "border-amber-400 bg-amber-50 ring-2 ring-amber-200" : message.included_in_context ? "border-[#cddfd2] bg-[#fcfbf8]" : "border-stone-200 bg-stone-100/70"}`}>
                      <div className="flex flex-wrap items-center justify-between gap-2"><div className="flex flex-wrap items-center gap-2"><Badge>Turn {index + 1}</Badge>{message.canonical_declaration && <Badge className="bg-[#e5f1ea] text-moss">正典宣言</Badge>}<Badge className={message.included_in_context ? "bg-[#e5f1ea] text-moss" : "bg-stone-200 text-stone-600"}>{message.included_in_context ? "参照する" : "参照しない"}</Badge><span className="text-xs text-stone-500">{dateTime(message.created_at_unix)}</span></div><Button variant={message.included_in_context ? "outline" : "secondary"} size="sm" disabled={busy === `message-${message.id}`} onClick={() => onToggleMessageContext(activeThread.id, message.id, !message.included_in_context)}>{busy === `message-${message.id}` ? <LoaderCircle className="animate-spin" size={14} /> : message.included_in_context ? <EyeOff size={14} /> : <Eye size={14} />}{message.included_in_context ? "参照から外す" : "参照に戻す"}</Button></div>
                      <details className="mt-3"><summary className="cursor-pointer text-xs font-medium text-stone-600">送信Snapshot全文</summary><pre className="mt-2 max-h-56 overflow-auto whitespace-pre-wrap break-words rounded-xl bg-stone-100 p-3 font-mono text-xs leading-5">{message.final_prompt_preview}</pre></details>
                      <div className="mt-3 rounded-xl border border-[#dce8df] bg-white p-3">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                          <p className="text-xs font-semibold text-moss">{message.provider} / {message.model_id}</p>
                          <div className="flex flex-wrap gap-1">
                            <Button
                              type="button"
                              variant="quiet"
                              size="sm"
                              onClick={() => void writeAssistantTextToClipboard(message.id, message.response_text, "このターンの応答全文")}
                            >
                              <Copy size={13} />一ターン全文
                            </Button>
                            <Button
                              type="button"
                              variant="quiet"
                              size="sm"
                              onMouseDown={(event) => event.preventDefault()}
                              onClick={() => void copySelectedAssistantText(message.id)}
                            >
                              <TextSelect size={13} />選択部分
                            </Button>
                            <Button
                              type="button"
                              variant="quiet"
                              size="sm"
                              disabled={!message.response_text}
                              onClick={() => {
                                if (hasHeldText) {
                                  setPendingHoldMessageId(message.id);
                                } else {
                                  holdAssistantMessage(message, index + 1);
                                }
                              }}
                            >
                              <Pin size={13} />保持文章にする
                            </Button>
                          </div>
                        </div>
                        {pendingHoldMessageId === message.id && (
                          <div className="mt-2 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-xs text-amber-950">
                            <p>現在の保持文章を破棄して、Turn {index + 1} の応答へ置き換えますか？</p>
                            <div className="flex gap-1">
                              <Button type="button" variant="quiet" size="sm" onClick={() => setPendingHoldMessageId(null)}>やめる</Button>
                              <Button type="button" variant="outline" size="sm" onClick={() => holdAssistantMessage(message, index + 1)}>置き換える</Button>
                            </div>
                          </div>
                        )}
                        <p id={`assistant-response-${message.id}`} className="mt-2 whitespace-pre-wrap text-sm leading-6 text-stone-700">{message.response_text}</p>
                        {copyFeedback?.messageId === message.id && (
                          <p className={`mt-2 flex items-center gap-1.5 text-xs ${copyFeedback.success ? "text-moss" : "text-amber-800"}`} role="status">
                            {copyFeedback.success && <ClipboardCheck size={13} />}
                            {copyFeedback.text}
                          </p>
                        )}
                      </div>
                      <p className="mt-2 text-xs text-stone-500">Token: input {message.input_tokens ?? "不明"} / output {message.output_tokens ?? "不明"} / reasoning {message.reasoning_tokens ?? "不明"} / total {message.total_tokens ?? "不明"}{message.finish_reason ? ` · 終了: ${message.finish_reason}` : ""}</p>
                      {!message.included_in_context && <p className="mt-2 text-xs leading-5 text-stone-500">この送受信はThreadに保存したまま、今後のPromptには含めません。</p>}
                    </article>
                  ))}
                </div>
              </div>
            )}
            <details className="mt-4 rounded-xl border border-stone-200 px-3 py-2">
              <summary className="cursor-pointer text-xs font-medium text-stone-600">正典宣言メモ（{canonicalMemos.length}件）</summary>
              <div className="mt-3 space-y-3 border-t border-stone-100 pt-3">
                {canonicalMemos.length === 0 ? <p className="text-xs text-stone-500">まだありません。</p> : (
                  <>
                    <div className="max-h-40 space-y-2 overflow-y-auto">
                      {canonicalMemos.map((memo) => (
                        <button key={memo.id} onClick={() => setSelectedMemoId(memo.id)} className={`w-full rounded-lg border p-2 text-left text-xs transition ${selectedMemoId === memo.id ? "border-[#9fbea8] bg-[#eef6f0]" : "border-transparent bg-stone-50 hover:border-stone-200"}`}>
                          <div className="flex items-center gap-2"><CheckCircle2 className="shrink-0 text-moss" size={13} /><span>{dateTime(memo.declared_at_unix)}</span>{memo.source_thread_deleted && <Badge>元Thread削除済み</Badge>}</div>
                          <p className="mt-1 line-clamp-2 whitespace-pre-wrap leading-5 text-stone-700">{memo.user_input}</p>
                        </button>
                      ))}
                    </div>
                    {selectedMemo && (
                      <div className="rounded-xl border border-[#cddfd2] bg-[#f8faf8] p-3">
                        <div className="flex flex-wrap items-center justify-between gap-2"><p className="text-xs font-semibold text-moss">正典宣言メモ詳細</p><span className="text-xs text-stone-500">{dateTime(selectedMemo.declared_at_unix)}</span></div>
                        <pre className="mt-3 max-h-48 overflow-auto whitespace-pre-wrap break-words rounded-lg bg-white p-3 font-mono text-xs leading-5 text-stone-700">{selectedMemo.user_input}</pre>
                        <p className="mt-2 break-all text-[11px] text-stone-500">Memo ID: {selectedMemo.id}</p>
                        <div className="mt-3 flex flex-wrap gap-2">
                          <Button variant="outline" size="sm" disabled={selectedMemo.source_thread_deleted} onClick={() => onOpenCanonicalMemoSource(selectedMemo)}><BookOpen size={14} />{selectedMemo.source_thread_deleted ? "元Thread削除済み" : "元ターンを開く"}</Button>
                          <Button size="sm" onClick={() => onAddCanonicalMemoContext(selectedMemo)}><Plus size={14} />今回のContextへ追加</Button>
                        </div>
                        <p className="mt-2 text-[11px] leading-5 text-stone-500">追加しても正式正典には変わりません。今回の送信候補でだけ、正典・参照Contextとして利用します。元ターンを開くと、次回の送信先もそのThreadへ切り替わります。</p>
                      </div>
                    )}
                  </>
                )}
              </div>
            </details>
          </div>
        </div>
      </Card>
    </section>
  );
}

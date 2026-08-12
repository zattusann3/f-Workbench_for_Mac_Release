import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  AlertCircle,
  ArrowDown,
  ArrowUp,
  Check,
  ChevronRight,
  Copy,
  Command as CommandIcon,
  Database,
  FileImage,
  FileText,
  FolderCog,
  FolderOpen,
  Info,
  Image as ImageIcon,
  LoaderCircle,
  Edit3,
  RefreshCw,
  Search,
  SlidersHorizontal,
  Sparkles,
  Trash2,
  X,
} from "lucide-react";
import { lazy, Suspense, useEffect, useMemo, useRef, useState, type RefObject } from "react";

import { Badge } from "./components/ui/badge";
import { Button } from "./components/ui/button";
import { Card } from "./components/ui/card";
import { DEFAULT_OPENAI_MODEL_ID, isSendableOpenAiModel } from "./lib/openaiModels";
import { DEFAULT_XAI_MODEL_ID, isSendableXaiModel } from "./lib/xaiModels";
import { ALIBABA_MODEL_STUDIO_PROVIDER_ID, DEFAULT_QWEN_MODEL_ID, isSendableQwenModel } from "./lib/qwenModels";
import { DEFAULT_GEMINI_MODEL_ID, GOOGLE_GEMINI_PROVIDER_ID, isSendableGeminiModel } from "./lib/geminiModels";
import { ANTHROPIC_CLAUDE_PROVIDER_ID, DEFAULT_ANTHROPIC_MODEL_ID, isSendableAnthropicModel } from "./lib/anthropicModels";
import { CommandPalette, type ReservedCommand } from "./components/CommandPalette";
import type { EditorLineCommand, EditorLineCommandRequest } from "./lib/editorLineCommands";
import { PromptConfirmation, statusLabel } from "./components/PromptConfirmation";
import { ProviderAndThreads } from "./components/ProviderAndThreads";
import type {
  CanonicalMemo,
  ContextRole,
  FileEntry,
  EditorCreateResult,
  EditorFile,
  EditorWorkspaceView,
  HeldText,
  ImagePreview,
  LocalProviderStatus,
  MarkdownStatus,
  ModelCacheStatus,
  PromptCandidate,
  PromptDraftResponse,
  ProjectScan,
  QwenWorkspaceStatus,
  RomajiAssistMode,
  ScanLimits,
  SelectedContext,
  SendResult,
  StartupProject,
  ThreadDetail,
  ThreadSummary,
} from "./types";

const DEFAULT_LIMITS: ScanLimits = { max_files: 100, max_total_mb: 200 };
const HELD_TEXT_MAX_BYTES = 5_000_000;
const WritingEditor = lazy(() => import("./components/WritingEditor").then((module) => ({ default: module.WritingEditor })));

function formatBytes(bytes: number) {
  if (bytes < 1_000_000) return `${Math.max(1, Math.round(bytes / 1_000))} KB`;
  return `${(bytes / 1_000_000).toFixed(bytes >= 10_000_000 ? 0 : 1)} MB`;
}

function friendlyError(error: unknown) {
  const message = String(error);
  return message.replace(/^Error: /, "");
}

function selectedContextKey(context: Pick<SelectedContext, "sourceKind" | "sourceId">) {
  return `${context.sourceKind}:${context.sourceId}`;
}

function focusWorkbenchControl(id: string) {
  const target = document.getElementById(id);
  target?.scrollIntoView({ behavior: "smooth", block: "center" });
  window.setTimeout(() => target?.focus({ preventScroll: true }), 250);
}

function exitBlockMessage(reason: string) {
  if (reason === "pending_exchange") return "未保存のAI応答があります。保存再試行・コピー・破棄のいずれかを行ってから終了してください。";
  if (reason === "provider_request") return "AIへ送信中です。応答またはエラーを確認してから終了してください。";
  if (reason === "snapshot_recovery") return "AI応答のSnapshotを保存中です。完了してから終了してください。";
  if (reason === "romaji_conversion") return "ローマ字変換の応答を待っています。完了してから終了してください。";
  if (reason === "candidate_build") return "送信候補を組み立てています。完了してから終了してください。";
  if (reason === "project_switch") return "Projectを切り替えています。完了してから終了してください。";
  return "終了前の安全確認を完了できなかったため、安全側で終了を止めました。";
}

export default function App() {
  const [project, setProject] = useState<ProjectScan | null>(null);
  const [limits, setLimits] = useState<ScanLimits>(DEFAULT_LIMITS);
  const [selected, setSelected] = useState<SelectedContext[]>([]);
  const [systemPrompt, setSystemPrompt] = useState("");
  const [userInput, setUserInput] = useState("");
  const [romajiAssistMode, setRomajiAssistMode] = useState<RomajiAssistMode>("auto");
  const [canonicalDeclaration, setCanonicalDeclaration] = useState(false);
  const [candidate, setCandidate] = useState<PromptCandidate | null>(null);
  const [draftToken, setDraftToken] = useState<string | null>(null);
  const [approved, setApproved] = useState(false);
  const [needsReview, setNeedsReview] = useState(false);
  const [loadingProject, setLoadingProject] = useState(false);
  const [loadingFile, setLoadingFile] = useState<string | null>(null);
  const [savingStatus, setSavingStatus] = useState<string | null>(null);
  const [savingSystemPrompt, setSavingSystemPrompt] = useState(false);
  const [buildingCandidate, setBuildingCandidate] = useState(false);
  const [sending, setSending] = useState(false);
  const [pendingSendRecovery, setPendingSendRecovery] = useState<SendResult | null>(null);
  const [recoveryBusy, setRecoveryBusy] = useState(false);
  const [romajiConversionBusy, setRomajiConversionBusy] = useState(false);
  const [providerBusy, setProviderBusy] = useState<string | null>(null);
  const [apiKeySaved, setApiKeySaved] = useState<Record<string, boolean>>({ openai: false, xai: false, [ALIBABA_MODEL_STUDIO_PROVIDER_ID]: false, [GOOGLE_GEMINI_PROVIDER_ID]: false, [ANTHROPIC_CLAUDE_PROVIDER_ID]: false });
  const [modelCaches, setModelCaches] = useState<Record<string, ModelCacheStatus | null>>({ openai: null, xai: null, [GOOGLE_GEMINI_PROVIDER_ID]: null, [ANTHROPIC_CLAUDE_PROVIDER_ID]: null });
  const [localProvider, setLocalProvider] = useState<LocalProviderStatus | null>(null);
  const [qwenWorkspace, setQwenWorkspace] = useState<QwenWorkspaceStatus | null>(null);
  const [selectedProvider, setSelectedProvider] = useState("openai");
  const [selectedModelId, setSelectedModelId] = useState(DEFAULT_OPENAI_MODEL_ID);
  const [threads, setThreads] = useState<ThreadSummary[]>([]);
  const [threadSearchQuery, setThreadSearchQuery] = useState("");
  const [activeThread, setActiveThread] = useState<ThreadDetail | null>(null);
  const [focusedMessageId, setFocusedMessageId] = useState<string | null>(null);
  const [canonicalMemos, setCanonicalMemos] = useState<CanonicalMemo[]>([]);
  const [preview, setPreview] = useState<ImagePreview | null>(null);
  const [loadingPreview, setLoadingPreview] = useState<string | null>(null);
  const [filter, setFilter] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [showLimitDialog, setShowLimitDialog] = useState(false);
  const [commandPaletteOpen, setCommandPaletteOpen] = useState(false);
  const [closeConfirmationOpen, setCloseConfirmationOpen] = useState(false);
  const [editorFile, setEditorFile] = useState<EditorFile | null>(null);
  const [editorContent, setEditorContent] = useState("");
  const [editorDirty, setEditorDirty] = useState(false);
  const [editorBusy, setEditorBusy] = useState<string | null>(null);
  const [editorConflict, setEditorConflict] = useState(false);
  const [editorDocumentKey, setEditorDocumentKey] = useState(0);
  const [editorLineCount, setEditorLineCount] = useState<number | null>(null);
  const [editorLineCommandRequest, setEditorLineCommandRequest] = useState<EditorLineCommandRequest | null>(null);
  const [editorWorkspaceView, setEditorWorkspaceView] = useState<EditorWorkspaceView>("document");
  const [heldText, setHeldText] = useState<HeldText | null>(null);
  const [heldTextDocumentKey, setHeldTextDocumentKey] = useState(0);
  const editorDirtyRef = useRef(false);
  const allowUnloadRef = useRef(false);
  const exclusionsRef = useRef<HTMLElement>(null);
  const limitsRef = useRef<HTMLElement>(null);
  const workflowLocked = loadingProject || buildingCandidate || sending || recoveryBusy || romajiConversionBusy || pendingSendRecovery !== null;
  editorDirtyRef.current = editorDirty;

  useEffect(() => {
    let active = true;
    async function restorePreviousProject() {
      setLoadingProject(true);
      try {
        // A Provider response that reached Core is the most valuable startup
        // state. Hydrate it independently so a broken model cache, Keychain
        // lookup, or Project rescan can never hide the copy/save/discard path.
        const pendingExchange = await invoke<SendResult | null>("get_pending_exchange");
        if (active) setPendingSendRecovery(pendingExchange);
      } catch (pendingError) {
        if (active) setError(`未保存AI応答の有無を確認できませんでした: ${friendlyError(pendingError)}`);
      }

      try {
        const startup = await invoke<StartupProject>("load_startup_project");
        if (!active) return;
        setLimits(startup.limits);
        setProject(startup.project);
        setNotice(startup.notice);

        try {
          const [openAiKey, xaiKey, qwenKey, geminiKey, anthropicKey, openAiCache, xaiCache, geminiCache, anthropicCache, localStatus, qwenWorkspaceStatus] = await Promise.all([
            invoke<boolean>("get_provider_api_key_status", { providerId: "openai" }),
            invoke<boolean>("get_provider_api_key_status", { providerId: "xai" }),
            invoke<boolean>("get_provider_api_key_status", { providerId: ALIBABA_MODEL_STUDIO_PROVIDER_ID }),
            invoke<boolean>("get_provider_api_key_status", { providerId: GOOGLE_GEMINI_PROVIDER_ID }),
            invoke<boolean>("get_provider_api_key_status", { providerId: ANTHROPIC_CLAUDE_PROVIDER_ID }),
            invoke<ModelCacheStatus>("get_provider_model_cache", { providerId: "openai" }),
            invoke<ModelCacheStatus>("get_provider_model_cache", { providerId: "xai" }),
            invoke<ModelCacheStatus>("get_provider_model_cache", { providerId: GOOGLE_GEMINI_PROVIDER_ID }),
            invoke<ModelCacheStatus>("get_provider_model_cache", { providerId: ANTHROPIC_CLAUDE_PROVIDER_ID }),
            invoke<LocalProviderStatus>("get_local_provider_status"),
            invoke<QwenWorkspaceStatus>("get_qwen_workspace_settings"),
          ]);
          if (!active) return;
          setApiKeySaved({ openai: openAiKey, xai: xaiKey, [ALIBABA_MODEL_STUDIO_PROVIDER_ID]: qwenKey, [GOOGLE_GEMINI_PROVIDER_ID]: geminiKey, [ANTHROPIC_CLAUDE_PROVIDER_ID]: anthropicKey });
          setModelCaches({ openai: openAiCache, xai: xaiCache, [GOOGLE_GEMINI_PROVIDER_ID]: geminiCache, [ANTHROPIC_CLAUDE_PROVIDER_ID]: anthropicCache });
          setLocalProvider(localStatus);
          setQwenWorkspace(qwenWorkspaceStatus);
        } catch (providerStartupError) {
          if (active) setError(`Provider設定の初期表示を一部読み込めませんでした: ${friendlyError(providerStartupError)}`);
        }

        if (startup.project) {
          const [savedPrompt, savedThreads, memos] = await Promise.all([
            invoke<string>("get_system_prompt"),
            invoke<ThreadSummary[]>("list_threads"),
            invoke<CanonicalMemo[]>("list_canonical_memos"),
          ]);
          if (active) {
            setSystemPrompt(savedPrompt);
            setThreads(savedThreads);
            setCanonicalMemos(memos);
          }
        }
      } catch (startupError) {
        if (active) setError(friendlyError(startupError));
      } finally {
        if (active) setLoadingProject(false);
      }
    }
    void restorePreviousProject();
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    if (!editorDirty && !pendingSendRecovery) return;
    const warnBeforeClose = (event: BeforeUnloadEvent) => {
      if (allowUnloadRef.current) return;
      event.preventDefault();
      event.returnValue = "";
    };
    window.addEventListener("beforeunload", warnBeforeClose);
    return () => window.removeEventListener("beforeunload", warnBeforeClose);
  }, [editorDirty, pendingSendRecovery]);

  useEffect(() => {
    let disposed = false;
    let unlisten: UnlistenFn | undefined;

    void getCurrentWindow().onCloseRequested(async (event) => {
      let blockedReason: string | null;
      try {
        blockedReason = await invoke<string | null>("get_exit_block_reason");
      } catch (closeCheckError) {
        event.preventDefault();
        const message = `終了前の安全確認に失敗したため、終了を止めました: ${friendlyError(closeCheckError)}`;
        setError(message);
        return;
      }

      if (blockedReason) {
        event.preventDefault();
        const message = exitBlockMessage(blockedReason);
        setError(message);
        if (blockedReason === "pending_exchange") {
          try {
            const pending = await invoke<SendResult | null>("get_pending_exchange");
            if (pending) setPendingSendRecovery(pending);
          } catch {
            // The close remains blocked even if UI hydration fails.
          }
        }
        return;
      }

      if (editorDirtyRef.current) {
        event.preventDefault();
        setCloseConfirmationOpen(true);
        return;
      }
      allowUnloadRef.current = true;
    }).then((stop) => {
      if (disposed) stop();
      else unlisten = stop;
    }).catch((listenerError) => {
      if (!disposed) setError(`終了保護を開始できませんでした: ${friendlyError(listenerError)}`);
    });

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    if (!editorDirty) setCloseConfirmationOpen(false);
  }, [editorDirty]);

  async function closeWindowDiscardingEditorChanges() {
    allowUnloadRef.current = true;
    setCloseConfirmationOpen(false);
    try {
      await getCurrentWindow().destroy();
    } catch (closeError) {
      allowUnloadRef.current = false;
      setError(`ウィンドウを閉じられませんでした: ${friendlyError(closeError)}`);
    }
  }

  useEffect(() => {
    let disposed = false;
    let unlisten: UnlistenFn | undefined;

    void listen<string>("workbench-exit-blocked", ({ payload }) => {
      const message = exitBlockMessage(payload);
      setError(message);
      if (payload === "pending_exchange") {
        void invoke<SendResult | null>("get_pending_exchange")
          .then((pending) => {
            if (pending) setPendingSendRecovery(pending);
          })
          .catch(() => undefined);
      }
    }).then((stop) => {
      if (disposed) stop();
      else unlisten = stop;
    }).catch((listenerError) => {
      if (!disposed) setError(`アプリ終了保護の通知を準備できませんでした: ${friendlyError(listenerError)}`);
    });

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    const saveWithShortcut = (event: KeyboardEvent) => {
      if (!(event.metaKey || event.ctrlKey) || event.key.toLocaleLowerCase() !== "s") return;
      const panel = document.getElementById("writing-editor");
      if (!editorFile || !panel?.contains(document.activeElement)) return;
      event.preventDefault();
      if (editorDirty && !editorBusy && !workflowLocked) void saveWritingFile();
    };
    window.addEventListener("keydown", saveWithShortcut);
    return () => window.removeEventListener("keydown", saveWithShortcut);
  }, [editorFile, editorDirty, editorBusy, editorContent, workflowLocked]);

  function invalidateReview() {
    if (candidate || approved) setNeedsReview(true);
    setCandidate(null);
    setDraftToken(null);
    setApproved(false);
  }

  async function loadProjectHistory(query = threadSearchQuery) {
    const [savedThreads, memos] = await Promise.all([
      query.trim()
        ? invoke<ThreadSummary[]>("search_threads", { query })
        : invoke<ThreadSummary[]>("list_threads"),
      invoke<CanonicalMemo[]>("list_canonical_memos"),
    ]);
    setThreads(savedThreads);
    setCanonicalMemos(memos);
  }

  async function loadSavedSystemPrompt() {
    const savedPrompt = await invoke<string>("get_system_prompt");
    setSystemPrompt(savedPrompt);
  }

  const visibleMarkdown = useMemo(() => {
    if (!project) return [];
    const normalized = filter.trim().toLocaleLowerCase();
    if (!normalized) return project.markdown_files;
    return project.markdown_files.filter((file) =>
      `${file.file_name} ${file.relative_path}`.toLocaleLowerCase().includes(normalized),
    );
  }, [filter, project]);

  const providerReady = selectedProvider === "openai"
    ? apiKeySaved.openai && isSendableOpenAiModel(selectedModelId)
    : selectedProvider === "xai"
      ? apiKeySaved.xai && isSendableXaiModel(selectedModelId)
      : selectedProvider === ALIBABA_MODEL_STUDIO_PROVIDER_ID
        ? Boolean(apiKeySaved[ALIBABA_MODEL_STUDIO_PROVIDER_ID] && qwenWorkspace?.configured && isSendableQwenModel(selectedModelId))
        : selectedProvider === GOOGLE_GEMINI_PROVIDER_ID
          ? Boolean(apiKeySaved[GOOGLE_GEMINI_PROVIDER_ID] && isSendableGeminiModel(selectedModelId))
          : selectedProvider === ANTHROPIC_CLAUDE_PROVIDER_ID
            ? Boolean(apiKeySaved[ANTHROPIC_CLAUDE_PROVIDER_ID] && isSendableAnthropicModel(selectedModelId))
          : Boolean(
        localProvider?.available
        && localProvider.models.some((model) => model.id === selectedModelId),
      );

  async function chooseProject() {
    if (editorBusy || workflowLocked) return;
    if (!confirmDiscardEditorChanges("別のProjectを開く")) return;
    setError(null);
    setNotice(null);
    setPreview(null);
    setLoadingProject(true);
    try {
      const scan = await invoke<ProjectScan>("select_project", { limits });
      setProject(scan);
      setLimits(scan.limits);
      setSelected([]);
      setUserInput("");
      setRomajiAssistMode("auto");
      setCanonicalDeclaration(false);
      setCandidate(null);
      setDraftToken(null);
      setApproved(false);
      setNeedsReview(false);
      setFilter("");
      setActiveThread(null);
      setHeldText(null);
      setEditorWorkspaceView("document");
      clearWritingEditor();
      setShowLimitDialog(scan.limit_reached);
      await loadSavedSystemPrompt();
      setThreadSearchQuery("");
      await loadProjectHistory("");
    } catch (selectionError) {
      const message = friendlyError(selectionError);
      if (message !== "フォルダの選択を取り消しました") setError(message);
    } finally {
      setLoadingProject(false);
    }
  }

  async function rescan(excludedFolders = project?.excluded_folders ?? []) {
    if (!project) return;
    if (editorBusy || workflowLocked) return;
    if (!confirmDiscardEditorChanges("Projectを再探索する")) return;
    setError(null);
    setPreview(null);
    setLoadingProject(true);
    try {
      const scan = await invoke<ProjectScan>("rescan_project", {
        limits,
        excludedFolders,
      });
      setProject(scan);
      setLimits(scan.limits);
      setSelected([]);
      clearWritingEditor();
      invalidateReview();
      setShowLimitDialog(scan.limit_reached);
    } catch (rescanError) {
      setError(friendlyError(rescanError));
    } finally {
      setLoadingProject(false);
    }
  }

  function confirmDiscardEditorChanges(action: string) {
    if (!editorDirty) return true;
    return window.confirm(`「${editorFile?.file_name ?? "編集中のファイル"}」に未保存の変更があります。変更を破棄して${action}操作を続けますか？`);
  }

  function clearWritingEditor() {
    setEditorFile(null);
    setEditorContent("");
    setEditorDirty(false);
    setEditorConflict(false);
    setEditorBusy(null);
    setEditorLineCount(null);
    setEditorLineCommandRequest(null);
  }

  async function openWritingFile(file: FileEntry, force = false) {
    if (editorBusy) return;
    if (!force && editorFile?.relative_path === file.relative_path) {
      document.getElementById("writing-editor")?.scrollIntoView({ behavior: "smooth", block: "start" });
      return;
    }
    if (!force && !confirmDiscardEditorChanges("別のファイルを開く")) return;
    setError(null);
    setEditorBusy("open");
    try {
      const opened = await invoke<EditorFile>("open_editor_file", { relativePath: file.relative_path });
      setEditorFile(opened);
      setEditorContent(opened.content);
      setEditorDirty(false);
      setEditorConflict(false);
      setEditorLineCount(opened.line_count);
      setEditorWorkspaceView("document");
      setEditorDocumentKey((current) => current + 1);
      window.setTimeout(() => document.getElementById("writing-editor")?.scrollIntoView({ behavior: "smooth", block: "start" }), 0);
    } catch (openError) {
      setError(friendlyError(openError));
    } finally {
      setEditorBusy(null);
    }
  }

  async function createWritingFile(directory: string, fileName: string, extension: "md" | "txt") {
    if (editorBusy) return false;
    if (!confirmDiscardEditorChanges("新しいファイルを作成する")) return false;
    setError(null);
    setEditorBusy("create");
    try {
      const result = await invoke<EditorCreateResult>("create_editor_file", { directory, fileName, extension });
      setProject(result.project);
      setEditorFile(result.file);
      setEditorContent(result.file.content);
      setEditorDirty(false);
      setEditorConflict(false);
      setEditorLineCount(result.file.line_count);
      setEditorWorkspaceView("document");
      setEditorDocumentKey((current) => current + 1);
      invalidateReview();
      setNotice(`${result.file.relative_path} を作成しました。自動保存はしません。`);
      return true;
    } catch (createError) {
      setError(friendlyError(createError));
      return false;
    } finally {
      setEditorBusy(null);
    }
  }

  async function saveWritingFile() {
    if (!editorFile || !editorDirty) return;
    setError(null);
    setEditorBusy("save");
    try {
      const saved = await invoke<EditorFile>("save_editor_file", {
        relativePath: editorFile.relative_path,
        expectedRevision: editorFile.revision,
        content: editorContent,
      });
      setEditorFile(saved);
      setEditorContent(saved.content);
      setEditorDirty(false);
      setEditorConflict(false);
      setEditorLineCount(saved.line_count);
      setProject((current) => current ? {
        ...current,
        markdown_files: current.markdown_files.map((file) => (
          file.relative_path === saved.relative_path ? { ...file, size_bytes: saved.size_bytes } : file
        )),
      } : current);
      setSelected((current) => current.map((context) => (
        context.sourceKind === "project_file" && context.sourceId === saved.relative_path
          ? { ...context, content: saved.content, sizeBytes: saved.size_bytes }
          : context
      )));
      invalidateReview();
      setNotice(`${saved.relative_path} を安全に保存しました。選択中Contextも保存済み本文へ更新しました。`);
    } catch (saveError) {
      const message = friendlyError(saveError);
      if (message.includes("EDITOR_CONFLICT:")) setEditorConflict(true);
      setError(message.replace("EDITOR_CONFLICT: ", ""));
    } finally {
      setEditorBusy(null);
    }
  }

  function changeEditorContent(content: string, lineCount: number) {
    setEditorContent(content);
    setEditorLineCount(lineCount);
    setEditorDirty(content !== (editorFile?.content ?? ""));
  }

  function runEditorLineCommand(command: EditorLineCommand) {
    if (!editorFile) return;
    setEditorWorkspaceView("document");
    setEditorLineCommandRequest((current) => ({
      sequence: (current?.sequence ?? 0) + 1,
      command,
    }));
  }

  function holdAssistantResponse(candidate: HeldText) {
    const sizeBytes = new TextEncoder().encode(candidate.content).length;
    if (sizeBytes > HELD_TEXT_MAX_BYTES) {
      setError("保持文章の上限は5MBです。現在の保持文章は変更していません。");
      return false;
    }
    setError(null);
    setHeldText(candidate);
    setHeldTextDocumentKey((current) => current + 1);
    setEditorWorkspaceView("held_text");
    setNotice(`Turn ${candidate.sourceTurn} のAssistant応答を一時保持しました。Projectや履歴には保存していません。`);
    window.setTimeout(() => document.getElementById("writing-editor")?.scrollIntoView({ behavior: "smooth", block: "start" }), 0);
    return true;
  }

  function clearHeldText() {
    setHeldText(null);
    setNotice("保持文章を消去しました。元のAssistant応答Snapshotは変更していません。");
  }

  function changeHeldTextContent(content: string) {
    const sizeBytes = new TextEncoder().encode(content).length;
    if (sizeBytes > HELD_TEXT_MAX_BYTES) {
      setError("保持文章の上限は5MBです。上限を超える編集は反映していません。");
      return;
    }
    setError(null);
    setHeldText((current) => current ? { ...current, content } : current);
  }

  function showHeldTextLimitError() {
    setError("保持文章の上限は5MBです。上限を超える編集は反映していません。");
  }

  function reportHeldTextApplied(replacedSelection: boolean) {
    setError(null);
    setNotice(replacedSelection
      ? "保持文章で選択範囲を置換しました。本文は未保存です。"
      : "保持文章をカーソル位置へ挿入しました。本文は未保存です。");
  }

  function reportHeldTextApplyError(message: string) {
    setError(message);
  }

  function reportConversionError(message: string) {
    setNotice(null);
    setError(message);
  }

  function reportConversionNotice(message: string) {
    setError(null);
    setNotice(message);
  }

  function quoteHeldTextToUserInput() {
    if (!heldText || !heldText.content.trim()) {
      setError("引用できる保持文章がありません。");
      return;
    }
    const sourceTitle = heldText.sourceThreadTitle.replace(/\s+/g, " ").trim() || "名称なし";
    const editedLabel = heldText.content === heldText.originalContent ? "" : " / 編集済み";
    const header = `[保持文章からの参照: ${sourceTitle} / Turn ${heldText.sourceTurn}${editedLabel}]`;
    const quotedContent = heldText.content.split("\n").map((line) => line ? `> ${line}` : ">").join("\n");
    const referenceBlock = `${header}\n\n${quotedContent}`;
    const separator = userInput.length === 0 || userInput.endsWith("\n\n") ? "" : userInput.endsWith("\n") ? "\n" : "\n\n";
    const nextUserInput = `${userInput}${separator}${referenceBlock}`;
    if (new TextEncoder().encode(nextUserInput).length > HELD_TEXT_MAX_BYTES) {
      setError("引用追加後のUser Inputが5MBを超えるため、内容を変更しませんでした。");
      return;
    }

    setUserInput(nextUserInput);
    setCanonicalDeclaration(false);
    invalidateReview();
    setError(null);
    setNotice("保持文章を引用としてUser Inputへ追加しました。正典宣言はオフに戻し、送信候補・承認を解除しました。");
    window.setTimeout(() => focusWorkbenchControl("user-input-field"), 0);
  }

  function closeWritingEditor() {
    if (editorBusy) return;
    if (!confirmDiscardEditorChanges("Editorを閉じる")) return;
    clearWritingEditor();
  }

  async function reloadWritingFile() {
    if (!editorFile || !editorConflict) return;
    if (editorBusy) return;
    const entry = project?.markdown_files.find((file) => file.relative_path === editorFile.relative_path);
    if (!entry) {
      setError("外部版がProject一覧にありません。Projectを再探索してください。");
      return;
    }
    await openWritingFile(entry, true);
  }

  async function addContext(file: FileEntry) {
    if (selected.some((context) => context.sourceKind === "project_file" && context.sourceId === file.relative_path)) return;
    setError(null);
    setLoadingFile(file.relative_path);
    try {
      const result = await invoke<{ relative_path: string; content: string }>("read_markdown_context", {
        relativePath: file.relative_path,
      });
      setSelected((current) => [
        ...current,
        {
          sourceKind: "project_file",
          sourceId: result.relative_path,
          relativePath: result.relative_path,
          fileName: file.file_name,
          sizeBytes: file.size_bytes,
          content: result.content,
          role: "reference",
          status: file.status,
        },
      ]);
      invalidateReview();
    } catch (contentError) {
      setError(friendlyError(contentError));
    } finally {
      setLoadingFile(null);
    }
  }

  function addCanonicalMemoContext(memo: CanonicalMemo) {
    const key = `canonical_memo:${memo.id}`;
    if (selected.some((context) => selectedContextKey(context) === key)) {
      setNotice("この正典宣言メモは、すでに今回のContextへ入っています。");
      return;
    }
    setSelected((current) => [
      ...current,
      {
        sourceKind: "canonical_memo",
        sourceId: memo.id,
        relativePath: `正典宣言メモ / ${memo.id}`,
        fileName: "正典宣言メモ",
        sizeBytes: new TextEncoder().encode(memo.user_input).length,
        content: memo.user_input,
        role: "reference",
        status: "canonical",
      },
    ]);
    invalidateReview();
    setNotice("正典宣言メモを今回のContextへ追加しました。送信前に順番と本文を確認してください。");
  }

  function removeContext(contextKey: string) {
    setSelected((current) => current.filter((context) => selectedContextKey(context) !== contextKey));
    invalidateReview();
  }

  function moveContext(index: number, direction: -1 | 1) {
    setSelected((current) => {
      const destination = index + direction;
      if (destination < 0 || destination >= current.length) return current;
      const next = [...current];
      [next[index], next[destination]] = [next[destination], next[index]];
      return next;
    });
    invalidateReview();
  }

  function setRole(contextKey: string, role: ContextRole) {
    setSelected((current) =>
      current.map((context) => (
        selectedContextKey(context) === contextKey && context.sourceKind === "project_file"
          ? { ...context, role }
          : context
      )),
    );
    invalidateReview();
  }

  async function showPreview(file: FileEntry) {
    setError(null);
    setLoadingPreview(file.relative_path);
    try {
      const result = await invoke<ImagePreview>("load_image_preview", { relativePath: file.relative_path });
      setPreview(result);
    } catch (previewError) {
      setError(friendlyError(previewError));
    } finally {
      setLoadingPreview(null);
    }
  }

  function toggleExclusion(folder: string) {
    if (!project) return;
    const currentlyExcluded = project.excluded_folders.includes(folder);
    const next = currentlyExcluded
      ? project.excluded_folders.filter((path) => path !== folder)
      : [...project.excluded_folders, folder];
    void rescan(next);
  }

  async function updateMarkdownStatus(file: FileEntry, status: MarkdownStatus) {
    setError(null);
    setSavingStatus(file.relative_path);
    try {
      const scan = await invoke<ProjectScan>("set_markdown_status", {
        relativePath: file.relative_path,
        status,
      });
      setProject(scan);
      setSelected((current) =>
        current.map((context) =>
          context.relativePath === file.relative_path ? { ...context, status } : context,
        ),
      );
      invalidateReview();
    } catch (statusError) {
      setError(friendlyError(statusError));
    } finally {
      setSavingStatus(null);
    }
  }

  async function saveCurrentSystemPrompt() {
    setError(null);
    setSavingSystemPrompt(true);
    try {
      await invoke("save_system_prompt", { content: systemPrompt });
    } catch (saveError) {
      setError(friendlyError(saveError));
    } finally {
      setSavingSystemPrompt(false);
    }
  }

  async function reloadProjectSettings() {
    setError(null);
    try {
      const scan = await invoke<ProjectScan>("reload_project_settings");
      setProject(scan);
      setSelected([]);
      invalidateReview();
      await loadSavedSystemPrompt();
      setNotice("Project設定を読み込み直しました。Contextの選択は安全のため外しています。");
    } catch (reloadError) {
      setError(friendlyError(reloadError));
    }
  }

  async function openDataDirectory() {
    setError(null);
    try {
      await invoke("open_workbench_data_directory");
    } catch (openError) {
      setError(friendlyError(openError));
    }
  }

  async function buildCandidate() {
    setError(null);
    setBuildingCandidate(true);
    try {
      await invoke("save_system_prompt", { content: systemPrompt });
      const draft = await invoke<PromptDraftResponse>("build_prompt_candidate", {
        request: {
          contexts: selected.map((context) => ({
            source_kind: context.sourceKind,
            ...(context.sourceKind === "project_file"
              ? { relative_path: context.sourceId }
              : { memo_id: context.sourceId }),
            role: context.sourceKind === "canonical_memo" ? "reference" : context.role,
          })),
          user_input: userInput,
          canonical_declaration: canonicalDeclaration,
          thread_id: activeThread?.id ?? null,
          provider: selectedProvider,
          model_id: selectedModelId,
          romaji_assist_mode: romajiAssistMode,
        },
      });
      setCandidate(draft.candidate);
      setDraftToken(draft.token);
      setApproved(false);
      setNeedsReview(false);
    } catch (buildError) {
      setError(friendlyError(buildError));
    } finally {
      setBuildingCandidate(false);
    }
  }

  async function approveCandidate() {
    if (!draftToken) return;
    setError(null);
    try {
      await invoke("approve_prompt_candidate", { token: draftToken });
      setApproved(true);
    } catch (approvalError) {
      setError(friendlyError(approvalError));
      invalidateReview();
    }
  }

  async function sendCandidate() {
    if (!draftToken || !approved || workflowLocked) return;
    setError(null);
    setSending(true);
    try {
      const result = await invoke<SendResult>("send_approved_prompt", { token: draftToken });
      setCandidate(null);
      setDraftToken(null);
      setApproved(false);
      setNeedsReview(false);
      if (result.project_root !== project?.root_path) {
        throw new Error("送信結果のProjectが現在のProjectと一致しません。自動では履歴へ反映しませんでした");
      }
      if (!result.snapshot_saved) {
        if (!result.recovery_id) throw new Error("未保存応答の回復IDを確認できませんでした");
        setPendingSendRecovery(result);
        setNotice(null);
        return;
      }
      if (!result.thread) throw new Error("保存済みThreadを読み込めませんでした");
      setActiveThread(result.thread);
      setNotice("送信とローカルSnapshotの保存が完了しました。応答はThreadで確認できます。");
      setUserInput("");
      setRomajiAssistMode("auto");
      setCanonicalDeclaration(false);
      await loadProjectHistory();
    } catch (sendError) {
      setError(friendlyError(sendError));
      invalidateReview();
    } finally {
      setSending(false);
    }
  }

  async function retryPendingSnapshotSave() {
    const recoveryId = pendingSendRecovery?.recovery_id;
    if (!recoveryId || recoveryBusy) return;
    setError(null);
    setRecoveryBusy(true);
    try {
      const result = await invoke<SendResult>("retry_pending_exchange_save", { recoveryId });
      if (!result.snapshot_saved || !result.thread) throw new Error("Snapshotの保存完了を確認できませんでした");
      setPendingSendRecovery(null);
      if (result.project_root === project?.root_path) {
        setActiveThread(result.thread);
        setUserInput("");
        setRomajiAssistMode("auto");
        setCanonicalDeclaration(false);
        await loadProjectHistory();
        setNotice("AIへ再送せず、保留していた応答のSnapshot保存だけ完了しました。");
      } else {
        setNotice("AIへ再送せず、元のProjectへSnapshotを保存しました。そのProjectを開くとThreadで確認できます。");
      }
    } catch (recoveryError) {
      setError(friendlyError(recoveryError));
    } finally {
      setRecoveryBusy(false);
    }
  }

  async function discardPendingSnapshot() {
    const recoveryId = pendingSendRecovery?.recovery_id;
    if (!recoveryId || recoveryBusy) return;
    if (!window.confirm("未保存のAI応答をWorkbenchの一時保持から破棄します。Providerへ送った事実や料金は取り消せません。必要なら先に本文をコピーしてください。")) return;
    setError(null);
    setRecoveryBusy(true);
    try {
      await invoke("discard_pending_exchange", { recoveryId });
      setPendingSendRecovery(null);
      setNotice("未保存のAI応答を一時保持から破棄しました。自動再送はしていません。");
    } catch (discardError) {
      setError(friendlyError(discardError));
    } finally {
      setRecoveryBusy(false);
    }
  }

  async function copyPendingResponse() {
    const responseText = pendingSendRecovery?.provider_response.response_text;
    if (!responseText) return;
    try {
      await navigator.clipboard.writeText(responseText);
      setNotice("未保存のAI応答本文をクリップボードへコピーしました。");
    } catch {
      setError("クリップボードへコピーできませんでした。応答欄を選択してCommand+Cを利用してください。");
    }
  }

  async function saveApiKey(providerId: string, value: string) {
    setError(null);
    setProviderBusy("api-key");
    try {
      await invoke("save_provider_api_key", { providerId, apiKey: value });
      setApiKeySaved((current) => ({ ...current, [providerId]: true }));
      const label = providerId === "xai" ? "xAI" : providerId === ALIBABA_MODEL_STUDIO_PROVIDER_ID ? "Alibaba Cloud Model Studio" : providerId === GOOGLE_GEMINI_PROVIDER_ID ? "Google Gemini" : providerId === ANTHROPIC_CLAUDE_PROVIDER_ID ? "Anthropic Claude" : "OpenAI";
      setNotice(`${label} APIキーをmacOS Keychainへ保存しました。キー本文は画面に残していません。`);
      return true;
    } catch (keyError) {
      setError(friendlyError(keyError));
      return false;
    } finally {
      setProviderBusy(null);
    }
  }

  async function deleteApiKey(providerId: string) {
    const label = providerId === "xai" ? "xAI" : providerId === ALIBABA_MODEL_STUDIO_PROVIDER_ID ? "Alibaba Cloud Model Studio" : providerId === GOOGLE_GEMINI_PROVIDER_ID ? "Google Gemini" : providerId === ANTHROPIC_CLAUDE_PROVIDER_ID ? "Anthropic Claude" : "OpenAI";
    if (!window.confirm(`macOS Keychainから${label} APIキーを削除します。よろしいですか？`)) return;
    setError(null);
    try {
      await invoke("delete_provider_api_key", { providerId });
      setApiKeySaved((current) => ({ ...current, [providerId]: false }));
      setNotice(`${label} APIキーをmacOS Keychainから削除しました。`);
    } catch (keyError) {
      setError(friendlyError(keyError));
    }
  }

  async function refreshModels(providerId: string) {
    setError(null);
    setProviderBusy("models");
    try {
      const cache = await invoke<ModelCacheStatus>("refresh_provider_models", { providerId });
      setModelCaches((current) => ({ ...current, [providerId]: cache }));
      const label = providerId === "xai" ? "xAI" : providerId === GOOGLE_GEMINI_PROVIDER_ID ? "Google Gemini" : providerId === ANTHROPIC_CLAUDE_PROVIDER_ID ? "Anthropic Claude" : "OpenAI";
      setNotice(`${label}のModel一覧を更新し、見えるJSONキャッシュへ保存しました。`);
    } catch (modelError) {
      setError(friendlyError(modelError));
    } finally {
      setProviderBusy(null);
    }
  }

  async function setCacheDays(providerId: string, days: number) {
    setError(null);
    try {
      const cache = await invoke<ModelCacheStatus>("set_model_cache_days", { providerId, days });
      setModelCaches((current) => Object.fromEntries(
        Object.entries(current).map(([id, status]) => [
          id,
          id === providerId ? cache : status ? { ...status, cache_days: days } : null,
        ]),
      ));
      setNotice(`モデル一覧キャッシュの有効期間を${days} dayにしました。`);
    } catch (settingsError) {
      setError(friendlyError(settingsError));
    }
  }

  async function refreshLocalProvider() {
    setError(null);
    setProviderBusy("local-models");
    try {
      const status = await invoke<LocalProviderStatus>("get_local_provider_status");
      setLocalProvider(status);
      if (selectedProvider === "lm_studio") {
        const currentStillLoaded = status.models.some((model) => model.id === selectedModelId);
        if (!currentStillLoaded) {
          setSelectedModelId(status.models[0]?.id ?? "");
          invalidateReview();
        }
      }
      setNotice(status.available
        ? status.models.length > 0
          ? `127.0.0.1:1234のLOCAL Serverから、ロード済みLLMを${status.models.length}件確認しました。自分で起動したLM Studioであることを確認してください。`
          : "127.0.0.1:1234のLOCAL Serverから応答がありました。自分で起動したLM Studioか確認し、使うLLMをロードしてください。"
        : status.notice ?? "LM Studioへ接続できませんでした。");
    } catch (localError) {
      setError(friendlyError(localError));
    } finally {
      setProviderBusy(null);
    }
  }

  async function saveQwenWorkspaceId(workspaceId: string) {
    setError(null);
    setProviderBusy("qwen-workspace");
    try {
      const status = await invoke<QwenWorkspaceStatus>("save_qwen_workspace_id", { workspaceId });
      setQwenWorkspace(status);
      invalidateReview();
      setNotice("Alibaba Cloud Model Studioの東京Workspace IDを保存しました。APIキーは別にKeychainへ保存します。");
      return true;
    } catch (workspaceError) {
      setError(friendlyError(workspaceError));
      return false;
    } finally {
      setProviderBusy(null);
    }
  }

  function changeProvider(providerId: string) {
    if (providerId === selectedProvider) return;
    setSelectedProvider(providerId);
    setSelectedModelId(providerId === "openai"
      ? DEFAULT_OPENAI_MODEL_ID
      : providerId === "xai"
        ? DEFAULT_XAI_MODEL_ID
        : providerId === ALIBABA_MODEL_STUDIO_PROVIDER_ID
          ? DEFAULT_QWEN_MODEL_ID
          : providerId === GOOGLE_GEMINI_PROVIDER_ID
            ? DEFAULT_GEMINI_MODEL_ID
            : providerId === ANTHROPIC_CLAUDE_PROVIDER_ID
              ? DEFAULT_ANTHROPIC_MODEL_ID
            : localProvider?.models[0]?.id ?? "");
    invalidateReview();
  }

  function changeProviderModel(modelId: string) {
    if (modelId === selectedModelId) return;
    setSelectedModelId(modelId);
    invalidateReview();
  }

  async function selectThread(threadId: string | null) {
    setError(null);
    try {
      const thread = threadId ? await invoke<ThreadDetail>("get_thread", { threadId }) : null;
      setActiveThread(thread);
      setFocusedMessageId(null);
      invalidateReview();
    } catch (threadError) {
      setError(friendlyError(threadError));
    }
  }

  async function openCanonicalMemoSource(memo: CanonicalMemo) {
    if (memo.source_thread_deleted) {
      setError("元Threadは削除済みです。正典宣言メモ本文は引き続き確認・Context追加できます。");
      return;
    }
    setError(null);
    try {
      const thread = await invoke<ThreadDetail>("get_thread", { threadId: memo.source_thread_id });
      if (!thread.messages.some((message) => message.id === memo.source_message_id)) {
        throw new Error("元Messageターンが見つかりませんでした");
      }
      setActiveThread(thread);
      setFocusedMessageId(memo.source_message_id);
      invalidateReview();
      setNotice("正典宣言が行われた元ターンを開き、次回の送信先もそのThreadへ切り替えました。");
    } catch (sourceError) {
      setError(friendlyError(sourceError));
    }
  }

  async function removeThread(threadId: string) {
    const target = threads.find((thread) => thread.id === threadId);
    if (!window.confirm(`Thread「${target?.title ?? "選択中のThread"}」を完全削除します。正典宣言メモは残ります。よろしいですか？`)) return;
    setError(null);
    try {
      await invoke("delete_thread", { threadId });
      setActiveThread(null);
      invalidateReview();
      await loadProjectHistory();
      setNotice("ThreadとMessage Snapshotを完全削除しました。正典宣言メモは残しています。");
    } catch (threadError) {
      setError(friendlyError(threadError));
    }
  }

  async function toggleMessageContext(threadId: string, messageId: string, included: boolean) {
    setError(null);
    setProviderBusy(`message-${messageId}`);
    try {
      const thread = await invoke<ThreadDetail>("set_message_context_inclusion", {
        threadId,
        messageId,
        included,
      });
      setActiveThread(thread);
      invalidateReview();
      await loadProjectHistory();
      setNotice(included ? "このターンを今後の会話履歴へ戻しました。" : "このターンはThreadに残したまま、今後の会話履歴から外しました。");
    } catch (threadError) {
      setError(friendlyError(threadError));
    } finally {
      setProviderBusy(null);
    }
  }

  async function searchThreadHistory(query: string) {
    setError(null);
    setProviderBusy("thread-search");
    try {
      const normalized = query.trim();
      const results = normalized
        ? await invoke<ThreadSummary[]>("search_threads", { query: normalized })
        : await invoke<ThreadSummary[]>("list_threads");
      setThreadSearchQuery(normalized);
      setThreads(results);
    } catch (threadError) {
      setError(friendlyError(threadError));
    } finally {
      setProviderBusy(null);
    }
  }

  async function renameActiveThread(threadId: string, title: string) {
    setError(null);
    setProviderBusy("thread-rename");
    try {
      const thread = await invoke<ThreadDetail>("rename_thread", { threadId, title });
      setActiveThread(thread);
      await loadProjectHistory();
      setNotice(`Thread名を「${thread.title}」へ変更しました。`);
      return null;
    } catch (threadError) {
      const message = friendlyError(threadError);
      setError(message);
      return message;
    } finally {
      setProviderBusy(null);
    }
  }

  async function exportThread(threadId: string) {
    setError(null);
    setProviderBusy("thread-export");
    try {
      const path = await invoke<string | null>("export_thread_markdown", { threadId });
      if (path) {
        const name = path.split("/").pop() ?? path;
        setNotice(`Threadを「${name}」へ書き出しました。`);
      }
    } catch (threadError) {
      setError(friendlyError(threadError));
    } finally {
      setProviderBusy(null);
    }
  }

  function changeSystemPrompt(value: string) {
    setSystemPrompt(value);
    invalidateReview();
  }

  function changeUserInput(value: string) {
    setUserInput(value);
    invalidateReview();
  }

  function changeRomajiAssistMode(value: RomajiAssistMode) {
    setRomajiAssistMode(value);
    invalidateReview();
  }

  function changeCanonicalDeclaration(value: boolean) {
    setCanonicalDeclaration(value);
    invalidateReview();
  }

  const reservedCommands: ReservedCommand[] = [
    {
      id: "\\project.open",
      label: project ? "別のProjectを選ぶ" : "Projectを選ぶ",
      description: "ユーザーが選んだローカルフォルダをProjectとして開きます。",
      keywords: ["folder", "フォルダ", "project"],
      disabled: workflowLocked,
      disabledReason: "送信または未保存応答の処理を先に完了してください。",
      run: chooseProject,
    },
    {
      id: "\\project.rescan",
      label: "Projectを再探索",
      description: "現在の除外設定と探索上限を使って資料一覧を更新します。",
      keywords: ["refresh", "再読込", "資料"],
      disabled: !project || loadingProject || workflowLocked,
      disabledReason: project ? "Projectの処理が終わるまで待ってください。" : "先にProjectを選んでください。",
      run: rescan,
    },
    {
      id: "\\thread.new",
      label: "新しいThread",
      description: "次回の送信を新しいThreadとして開始します。送信自体は行いません。",
      keywords: ["新規", "会話", "thread"],
      disabled: !project || workflowLocked,
      disabledReason: "先にProjectを選んでください。",
      run: async () => {
        await selectThread(null);
        focusWorkbenchControl("thread-search-input");
      },
    },
    {
      id: "\\thread.open",
      label: "Threadを開く",
      description: "Thread検索へ移動します。開くThreadは一覧から人が選びます。",
      keywords: ["検索", "履歴", "会話", "thread"],
      disabled: !project || workflowLocked,
      disabledReason: "先にProjectを選んでください。",
      run: () => focusWorkbenchControl("thread-search-input"),
    },
    {
      id: "\\context.select",
      label: "Context資料を選ぶ",
      description: "テキスト資料の絞り込みへ移動します。資料は一覧から人が選びます。",
      keywords: ["markdown", "txt", "資料", "context"],
      disabled: !project || workflowLocked,
      disabledReason: "先にProjectを選んでください。",
      run: () => focusWorkbenchControl("context-search-input"),
    },
    {
      id: "\\prompt.system",
      label: "System Promptを設定",
      description: "ProjectごとのSystem Prompt入力欄へ移動します。",
      keywords: ["設定", "system", "prompt"],
      disabled: !project || workflowLocked,
      disabledReason: "先にProjectを選んでください。",
      run: () => focusWorkbenchControl("system-prompt-input"),
    },
    {
      id: "\\prompt.input",
      label: "User Inputを書く",
      description: "今回AIへ伝えるUser Input欄へ移動します。",
      keywords: ["入力", "user", "prompt"],
      disabled: !project || workflowLocked,
      disabledReason: "先にProjectを選んでください。",
      run: () => focusWorkbenchControl("user-input-field"),
    },
    {
      id: "\\prompt.review",
      label: "送信内容を確認する",
      description: "Prompt確認エリアへ移動します。組立・承認・送信は画面で別々に行います。",
      keywords: ["承認", "送信", "確認", "review"],
      disabled: !project || workflowLocked,
      disabledReason: "先にProjectを選んでください。",
      run: () => focusWorkbenchControl("prompt-review-panel"),
    },
    {
      id: "\\provider.settings",
      label: "Provider設定へ移動",
      description: "ProviderとModelの選択欄へ移動します。選択変更は自動で承認を外します。",
      keywords: ["model", "openai", "lm studio", "設定"],
      disabled: !project || workflowLocked,
      disabledReason: "先にProjectを選んでください。",
      run: () => focusWorkbenchControl("provider-select"),
    },
    {
      id: "\\data.open",
      label: "データフォルダを開く",
      description: "Workbenchの見える設定・履歴データフォルダをFinderで開きます。",
      keywords: ["settings", "json", "sqlite", "finder"],
      run: openDataDirectory,
    },
  ];

  return (
    <main className="min-h-screen bg-canvas text-ink">
      <header className="border-b border-stone-200 bg-white/80 px-6 py-4 backdrop-blur md:px-10">
        <div className="mx-auto flex max-w-[1600px] items-center justify-between gap-4">
          <div className="flex items-center gap-3">
            <div className="grid h-10 w-10 place-items-center rounded-2xl bg-moss text-white shadow-sm">
              <Sparkles size={19} aria-hidden="true" />
            </div>
            <div>
              <h1 className="text-base font-semibold tracking-tight">f-Workbench</h1>
              <p className="text-xs text-stone-500">MVP · 確認して送り、履歴を残す</p>
            </div>
          </div>
          <div className="flex items-center gap-2">
            <Button variant="outline" onClick={() => setCommandPaletteOpen(true)}>
              <CommandIcon size={16} />
              <span className="hidden sm:inline">Command</span>
              <Badge className="hidden bg-stone-100 text-stone-500 md:inline-flex">⌘ K</Badge>
            </Button>
            <Button onClick={() => void chooseProject()} disabled={loadingProject || workflowLocked}>
              {loadingProject ? <LoaderCircle className="animate-spin" size={16} /> : <FolderOpen size={16} />}
              {project ? "別のフォルダを選ぶ" : "フォルダを選ぶ"}
            </Button>
          </div>
        </div>
      </header>

      <div className="mx-auto max-w-[1600px] px-6 py-7 md:px-10">
        {closeConfirmationOpen && (
          <div className="fixed inset-0 z-50 grid place-items-center bg-stone-950/35 px-5" role="dialog" aria-modal="true" aria-labelledby="close-confirmation-title">
            <Card className="w-full max-w-md p-5 shadow-xl">
              <h2 id="close-confirmation-title" className="text-base font-semibold">Editorに未保存の変更があります</h2>
              <p className="mt-2 text-sm leading-6 text-stone-600">終了すると、保存していない本文変更は失われます。</p>
              <div className="mt-5 flex flex-wrap justify-end gap-2">
                <Button variant="secondary" onClick={() => setCloseConfirmationOpen(false)}>やめる</Button>
                <Button className="bg-rose-700 hover:bg-rose-800" onClick={() => void closeWindowDiscardingEditorChanges()}>変更を破棄して終了</Button>
              </div>
            </Card>
          </div>
        )}

        {error && (
          <div className="mb-5 flex items-start justify-between gap-4 rounded-2xl border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-950">
            <div className="flex gap-2">
              <AlertCircle className="mt-0.5 shrink-0" size={17} />
              <p>{error}</p>
            </div>
            <Button variant="quiet" size="icon" aria-label="メッセージを閉じる" onClick={() => setError(null)}>
              <X size={16} />
            </Button>
          </div>
        )}

        {notice && (
          <div className="mb-5 flex items-start justify-between gap-4 rounded-2xl border border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-950">
            <div className="flex gap-2"><Info className="mt-0.5 shrink-0" size={17} /><p>{notice}</p></div>
            <Button variant="quiet" size="icon" aria-label="案内を閉じる" onClick={() => setNotice(null)}><X size={16} /></Button>
          </div>
        )}

        {pendingSendRecovery && (
          <section className="mb-5 overflow-hidden rounded-2xl border border-amber-300 bg-amber-50 shadow-sm" aria-live="assertive">
            <div className="border-b border-amber-200 px-5 py-4">
              <div className="flex items-start gap-3">
                <div className="grid h-9 w-9 shrink-0 place-items-center rounded-xl bg-amber-100 text-amber-900"><Database size={17} /></div>
                <div>
                  <h2 className="text-sm font-semibold text-amber-950">AI応答は届きましたが、Snapshotだけ未保存です</h2>
                  <p className="mt-1 text-xs leading-5 text-amber-900">Providerへは再送しません。Projectの復元状態にかかわらず、保存だけ再試行するか、本文をコピーしてから明示的に破棄できます。</p>
                  {pendingSendRecovery.storage_error && <p className="mt-2 rounded-lg bg-white/70 px-3 py-2 text-xs text-amber-950">保存エラー: {pendingSendRecovery.storage_error}</p>}
                </div>
              </div>
            </div>
            <div className="space-y-3 px-5 py-4">
              <div className="flex flex-wrap gap-2 text-xs text-stone-600">
                <Badge>{pendingSendRecovery.provider_response.provider} / {pendingSendRecovery.provider_response.model_id}</Badge>
                <Badge>Token {pendingSendRecovery.provider_response.total_tokens ?? "不明"}</Badge>
                <Badge>元Project: {pendingSendRecovery.project_root}</Badge>
              </div>
              <textarea readOnly value={pendingSendRecovery.provider_response.response_text} aria-label="未保存のAI応答本文" className="min-h-40 w-full resize-y rounded-xl border border-amber-200 bg-white p-3 text-sm leading-6 text-stone-800 outline-none" />
              <div className="flex flex-wrap gap-2">
                <Button onClick={() => void retryPendingSnapshotSave()} disabled={recoveryBusy}>{recoveryBusy ? <LoaderCircle className="animate-spin" size={15} /> : <RefreshCw size={15} />}Snapshot保存だけ再試行</Button>
                <Button variant="secondary" onClick={() => void copyPendingResponse()} disabled={recoveryBusy}><Copy size={15} />応答全文をコピー</Button>
                <Button variant="quiet" onClick={() => void discardPendingSnapshot()} disabled={recoveryBusy}><Trash2 size={15} />一時保持を破棄</Button>
              </div>
            </div>
          </section>
        )}

        {!project ? (
          <EmptyState onChoose={() => void chooseProject()} onOpenDataDirectory={() => void openDataDirectory()} loading={loadingProject} />
        ) : (
          <>
            <fieldset disabled={workflowLocked} className="contents">
              <ProjectSummary project={project} selectedCount={selected.length} onRescan={() => void rescan()} loading={loadingProject || workflowLocked} />

            <ProviderAndThreads
              apiKeySaved={apiKeySaved}
              modelCaches={modelCaches}
              localProvider={localProvider}
              qwenWorkspace={qwenWorkspace}
              selectedProvider={selectedProvider}
              selectedModelId={selectedModelId}
              threads={threads}
              activeThread={activeThread}
              focusedMessageId={focusedMessageId}
              canonicalMemos={canonicalMemos}
              threadSearchQuery={threadSearchQuery}
              busy={providerBusy}
              hasHeldText={heldText !== null}
              onSaveApiKey={saveApiKey}
              onDeleteApiKey={(providerId) => void deleteApiKey(providerId)}
              onRefreshModels={(providerId) => void refreshModels(providerId)}
              onSetCacheDays={(providerId, days) => void setCacheDays(providerId, days)}
              onRefreshLocalProvider={() => void refreshLocalProvider()}
              onSaveQwenWorkspaceId={saveQwenWorkspaceId}
              onSelectProvider={changeProvider}
              onSelectModel={changeProviderModel}
              onSelectThread={(threadId) => void selectThread(threadId)}
              onDeleteThread={(threadId) => void removeThread(threadId)}
              onSearchThreads={(query) => void searchThreadHistory(query)}
              onRenameThread={renameActiveThread}
              onExportThread={(threadId) => void exportThread(threadId)}
              onToggleMessageContext={(threadId, messageId, included) => void toggleMessageContext(threadId, messageId, included)}
              onOpenCanonicalMemoSource={(memo) => void openCanonicalMemoSource(memo)}
              onAddCanonicalMemoContext={addCanonicalMemoContext}
              onHoldAssistantResponse={holdAssistantResponse}
              onOpenDataDirectory={() => void openDataDirectory()}
            />

            <section ref={limitsRef} className="mb-5 rounded-2xl border border-stone-200 bg-[#fbfaf7] p-4">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="flex items-start gap-2">
                  <SlidersHorizontal className="mt-0.5 text-moss" size={17} />
                  <div>
                    <h2 className="text-sm font-semibold">探索の上限</h2>
                    <p className="mt-0.5 text-xs text-stone-500">ファイル名・パス・サイズだけを先に確認します。本文は選択後にだけ読みます。</p>
                  </div>
                </div>
                <div className="flex flex-wrap items-end gap-3">
                  <NumberField
                    label="件数"
                    value={limits.max_files}
                    unit="files"
                    onChange={(value) => setLimits((current) => ({ ...current, max_files: value }))}
                  />
                  <NumberField
                    label="容量"
                    value={limits.max_total_mb}
                    unit="MB"
                    onChange={(value) => setLimits((current) => ({ ...current, max_total_mb: value }))}
                  />
                  <Button variant="secondary" onClick={() => void rescan()} disabled={loadingProject}>
                    <RefreshCw size={15} /> 再探索
                  </Button>
                </div>
              </div>
            </section>

            <div className="grid gap-5 xl:grid-cols-[280px_minmax(360px,1fr)_minmax(340px,0.9fr)]">
              <ExclusionPanel project={project} onToggle={toggleExclusion} busy={loadingProject} panelRef={exclusionsRef} />
              <MarkdownPanel
                files={visibleMarkdown}
                allCount={project.markdown_files.length}
                selected={selected}
                filter={filter}
                loadingFile={loadingFile}
                savingStatus={savingStatus}
                onFilter={setFilter}
                onSelect={(file) => void addContext(file)}
                onRemove={(relativePath) => removeContext(`project_file:${relativePath}`)}
                onStatus={(file, status) => void updateMarkdownStatus(file, status)}
                onEdit={(file) => void openWritingFile(file)}
              />
              <SelectedPanel selected={selected} onRemove={removeContext} onMove={moveContext} onRole={setRole} />
            </div>

            <Suspense fallback={<Card className="mt-5 p-6 text-sm text-stone-500"><LoaderCircle className="mr-2 inline animate-spin" size={15} />執筆Editorを準備しています。</Card>}>
              <WritingEditor
                project={project}
                file={editorFile}
                documentKey={editorDocumentKey}
                content={editorContent}
                dirty={editorDirty}
                busy={editorBusy}
                conflict={editorConflict}
                activeWorkspaceView={editorWorkspaceView}
                heldText={heldText}
                heldTextDocumentKey={heldTextDocumentKey}
                lineCommandRequest={editorLineCommandRequest}
                localProvider={localProvider}
                apiKeySaved={apiKeySaved}
                qwenWorkspace={qwenWorkspace}
                onWorkspaceViewChange={setEditorWorkspaceView}
                onClearHeldText={clearHeldText}
                onHeldTextChange={changeHeldTextContent}
                onHeldTextLimitExceeded={showHeldTextLimitError}
                onHeldTextApplied={reportHeldTextApplied}
                onHeldTextApplyError={reportHeldTextApplyError}
                onQuoteHeldTextToUserInput={quoteHeldTextToUserInput}
                onConversionError={reportConversionError}
                onConversionNotice={reportConversionNotice}
                onConversionBusyChange={setRomajiConversionBusy}
                onContentChange={changeEditorContent}
                onSave={() => void saveWritingFile()}
                onClose={closeWritingEditor}
                onReloadConfirmed={() => void reloadWritingFile()}
                onCreate={createWritingFile}
              />
            </Suspense>

            <PromptConfirmation
              systemPrompt={systemPrompt}
              userInput={userInput}
              romajiAssistMode={romajiAssistMode}
              canonicalDeclaration={canonicalDeclaration}
              candidate={candidate}
              approved={approved}
              providerReady={providerReady}
              selectedProvider={selectedProvider}
              selectedModelId={selectedModelId}
              activeThreadTitle={activeThread?.title ?? null}
              needsReview={needsReview}
              savingSystemPrompt={savingSystemPrompt}
              buildingCandidate={buildingCandidate}
              sending={sending}
              onSystemPromptChange={changeSystemPrompt}
              onUserInputChange={changeUserInput}
              onRomajiAssistModeChange={changeRomajiAssistMode}
              onCanonicalDeclarationChange={changeCanonicalDeclaration}
              onSaveSystemPrompt={() => void saveCurrentSystemPrompt()}
              onReloadProjectSettings={() => void reloadProjectSettings()}
              onOpenDataDirectory={() => void openDataDirectory()}
              onBuildCandidate={() => void buildCandidate()}
              onApprove={() => void approveCandidate()}
              onSend={() => void sendCandidate()}
            />

              <ImagePanel files={project.image_files} preview={preview} loadingPath={loadingPreview} onPreview={(file) => void showPreview(file)} />
            </fieldset>
          </>
        )}
      </div>

      {showLimitDialog && project && (
        <LimitDialog
          scannedCount={project.candidate_count}
          scannedBytes={project.total_size_bytes}
          onSettings={() => {
            setShowLimitDialog(false);
            limitsRef.current?.scrollIntoView({ behavior: "smooth", block: "center" });
          }}
          onExclusions={() => {
            setShowLimitDialog(false);
            exclusionsRef.current?.scrollIntoView({ behavior: "smooth", block: "center" });
          }}
          onClose={() => setShowLimitDialog(false)}
        />
      )}

      <CommandPalette
        commands={reservedCommands}
        editorLineCount={workflowLocked ? null : editorLineCount}
        open={commandPaletteOpen}
        onOpenChange={setCommandPaletteOpen}
        onEditorLineCommand={runEditorLineCommand}
      />
    </main>
  );
}

function EmptyState({ onChoose, onOpenDataDirectory, loading }: { onChoose: () => void; onOpenDataDirectory: () => void; loading: boolean }) {
  return (
    <Card className="mx-auto mt-12 max-w-2xl overflow-hidden">
      <div className="border-b border-stone-100 bg-gradient-to-br from-[#f0ece4] to-[#fbfaf8] px-8 py-10">
        <div className="grid h-12 w-12 place-items-center rounded-2xl bg-white text-moss shadow-sm">
          <FolderOpen size={22} />
        </div>
        <h2 className="mt-6 text-2xl font-semibold tracking-tight">まず、資料フォルダを選ぼう</h2>
        <p className="mt-3 max-w-xl text-sm leading-6 text-stone-600">
          f-Workbenchはフォルダ内の見えるMarkdown／TXT資料を一覧にします。本文を開くのは、あなたがContextとして選んだ資料だけです。
        </p>
      </div>
      <div className="px-8 py-7">
        <ul className="space-y-3 text-sm text-stone-600">
          <li className="flex gap-3"><Check className="mt-0.5 text-moss" size={16} />隠し項目とシンボリックリンクは扱いません</li>
          <li className="flex gap-3"><Check className="mt-0.5 text-moss" size={16} />探索は初期値で100件／200MBまでです</li>
          <li className="flex gap-3"><Check className="mt-0.5 text-moss" size={16} />確認・承認後だけAIへ送り、成功した会話をローカル保存します</li>
        </ul>
        <div className="mt-8 flex flex-wrap gap-3">
          <Button onClick={onChoose} disabled={loading}>
            {loading ? <LoaderCircle className="animate-spin" size={16} /> : <FolderOpen size={16} />}
            フォルダを選ぶ
          </Button>
          <Button variant="quiet" onClick={onOpenDataDirectory}><FolderCog size={16} />データフォルダを開く</Button>
        </div>
      </div>
    </Card>
  );
}

function ProjectSummary({ project, selectedCount, onRescan, loading }: { project: ProjectScan; selectedCount: number; onRescan: () => void; loading: boolean }) {
  return (
    <div className="mb-5 flex flex-wrap items-center justify-between gap-4">
      <div>
        <div className="flex flex-wrap items-center gap-2">
          <h2 className="text-xl font-semibold tracking-tight">{project.project_name}</h2>
          <Badge>{project.markdown_files.length} Markdown / TXT</Badge>
          <Badge>{project.image_files.length} images</Badge>
          <Badge className={selectedCount ? "bg-[#e5f1ea] text-moss" : ""}>{selectedCount} Context選択中</Badge>
        </div>
        <p className="mt-1 max-w-3xl truncate text-xs text-stone-500" title={project.root_path}>{project.root_path}</p>
      </div>
      <Button variant="outline" onClick={onRescan} disabled={loading}>
        {loading ? <LoaderCircle className="animate-spin" size={16} /> : <RefreshCw size={16} />}
        いまの条件で再探索
      </Button>
    </div>
  );
}

function NumberField({ label, value, unit, onChange }: { label: string; value: number; unit: string; onChange: (value: number) => void }) {
  return (
    <label className="grid gap-1 text-xs font-medium text-stone-600">
      {label}
      <span className="flex items-center rounded-xl border border-stone-300 bg-white px-2 focus-within:border-moss focus-within:ring-2 focus-within:ring-moss/15">
        <input
          className="w-16 bg-transparent py-2 text-sm text-ink outline-none"
          min={1}
          type="number"
          value={value}
          onChange={(event) => onChange(Math.max(1, Number(event.target.value) || 1))}
        />
        <span className="text-xs text-stone-500">{unit}</span>
      </span>
    </label>
  );
}

function ExclusionPanel({ project, onToggle, busy, panelRef }: { project: ProjectScan; onToggle: (folder: string) => void; busy: boolean; panelRef: RefObject<HTMLElement> }) {
  return (
    <section ref={panelRef}>
      <Card className="h-fit overflow-hidden">
        <div className="border-b border-stone-100 px-5 py-4">
          <div className="flex items-center gap-2"><FolderCog className="text-moss" size={17} /><h2 className="text-sm font-semibold">除外するフォルダ</h2></div>
          <p className="mt-1 text-xs leading-5 text-stone-500">選んだフォルダ以下は探索しません。</p>
        </div>
        <div className="max-h-[530px] overflow-y-auto p-2">
          {project.directories.length === 0 ? (
            <p className="px-3 py-4 text-xs leading-5 text-stone-500">選べる子フォルダはありません。</p>
          ) : (
            project.directories.map((folder) => {
              const excluded = project.excluded_folders.includes(folder);
              return (
                <label key={folder} className="flex cursor-pointer items-start gap-2 rounded-xl px-3 py-2.5 text-sm hover:bg-stone-50">
                  <input className="mt-0.5 h-4 w-4 accent-[#416255]" type="checkbox" checked={excluded} disabled={busy} onChange={() => onToggle(folder)} />
                  <span className="break-all text-stone-700">{folder}</span>
                </label>
              );
            })
          )}
        </div>
      </Card>
    </section>
  );
}

function MarkdownPanel({ files, allCount, selected, filter, loadingFile, savingStatus, onFilter, onSelect, onRemove, onStatus, onEdit }: {
  files: FileEntry[];
  allCount: number;
  selected: SelectedContext[];
  filter: string;
  loadingFile: string | null;
  savingStatus: string | null;
  onFilter: (value: string) => void;
  onSelect: (file: FileEntry) => void;
  onRemove: (relativePath: string) => void;
  onStatus: (file: FileEntry, status: MarkdownStatus) => void;
  onEdit: (file: FileEntry) => void;
}) {
  const selectedPaths = new Set(
    selected
      .filter((context) => context.sourceKind === "project_file")
      .map((context) => context.sourceId),
  );
  return (
    <Card className="min-w-0 overflow-hidden">
      <div className="border-b border-stone-100 px-5 py-4">
        <div className="flex items-center justify-between gap-3"><div className="flex items-center gap-2"><FileText className="text-moss" size={17} /><h2 className="text-sm font-semibold">テキスト資料</h2></div><span className="text-xs text-stone-500">{files.length} / {allCount}</span></div>
        <label className="mt-3 flex items-center gap-2 rounded-xl border border-stone-200 bg-stone-50 px-3 py-2 focus-within:border-moss focus-within:ring-2 focus-within:ring-moss/15">
          <Search size={15} className="text-stone-400" />
          <input id="context-search-input" value={filter} onChange={(event) => onFilter(event.target.value)} className="w-full bg-transparent text-sm outline-none placeholder:text-stone-400" placeholder="名前やパスを絞り込む" />
        </label>
      </div>
      <div className="max-h-[530px] overflow-y-auto p-2">
        {files.length === 0 ? <p className="px-3 py-8 text-center text-sm text-stone-500">該当するMarkdown／TXT資料はありません。</p> : files.map((file) => {
          const isSelected = selectedPaths.has(file.relative_path);
          const busy = loadingFile === file.relative_path;
          return (
            <article key={file.relative_path} className="flex flex-wrap items-center gap-3 rounded-xl px-3 py-3 hover:bg-stone-50">
              <div className="grid h-9 w-9 shrink-0 place-items-center rounded-xl bg-[#f0ece4] text-moss"><FileText size={16} /></div>
              <div className="min-w-0 flex-1">
                <div className="flex flex-wrap items-center gap-2"><p className="truncate text-sm font-medium">{file.file_name}</p><Badge>{statusLabel(file.status)}</Badge></div>
                <p className="mt-0.5 truncate text-xs text-stone-500" title={file.relative_path}>{file.relative_path} · {formatBytes(file.size_bytes)}</p>
              </div>
              <label className="sr-only" htmlFor={`status-${file.relative_path}`}>資料の分類</label>
              <select
                id={`status-${file.relative_path}`}
                value={file.status}
                disabled={savingStatus === file.relative_path}
                onChange={(event) => onStatus(file, event.target.value as MarkdownStatus)}
                className="max-w-24 rounded-lg border border-stone-200 bg-white px-2 py-1.5 text-xs text-stone-600 outline-none focus:border-moss focus:ring-2 focus:ring-moss/15"
              >
                <option value="unclassified">未分類</option>
                <option value="canonical">正典</option>
                <option value="noncanonical">非正典</option>
                <option value="unreviewed">未審査</option>
                <option value="rejected">没</option>
              </select>
              <div className="ml-auto flex shrink-0 gap-1">
                <Button variant="quiet" size="sm" onClick={() => onEdit(file)}><Edit3 size={14} />編集</Button>
                {isSelected ? (
                  <Button variant="secondary" size="sm" onClick={() => onRemove(file.relative_path)}><Check size={14} /> 選択中</Button>
                ) : (
                  <Button variant="outline" size="sm" onClick={() => onSelect(file)} disabled={busy}>{busy ? <LoaderCircle className="animate-spin" size={14} /> : <ChevronRight size={14} />} 選ぶ</Button>
                )}
              </div>
            </article>
          );
        })}
      </div>
    </Card>
  );
}

function SelectedPanel({ selected, onRemove, onMove, onRole }: {
  selected: SelectedContext[];
  onRemove: (contextKey: string) => void;
  onMove: (index: number, direction: -1 | 1) => void;
  onRole: (contextKey: string, role: ContextRole) => void;
}) {
  return (
    <Card className="min-w-0 overflow-hidden">
      <div className="border-b border-stone-100 px-5 py-4"><div className="flex items-center gap-2"><Sparkles className="text-moss" size={17} /><h2 className="text-sm font-semibold">選択したContext</h2></div><p className="mt-1 text-xs leading-5 text-stone-500">この並びのまま、次のPrompt組立へ渡します。</p></div>
      <div className="max-h-[530px] space-y-3 overflow-y-auto p-3">
        {selected.length === 0 ? <p className="px-3 py-8 text-center text-sm leading-6 text-stone-500">左の一覧から資料を選ぶと、本文はここで初めて表示されます。</p> : selected.map((context, index) => (
          <article key={selectedContextKey(context)} className="rounded-2xl border border-stone-200 bg-[#fcfbf8] p-3">
            <div className="flex items-start justify-between gap-2"><div className="min-w-0"><div className="flex flex-wrap items-center gap-2"><Badge className="bg-[#e5f1ea] text-moss">{index + 1}</Badge><p className="truncate text-sm font-semibold">{context.fileName}</p><Badge>{statusLabel(context.status)}</Badge>{context.sourceKind === "canonical_memo" && <Badge className="bg-[#e5f1ea] text-moss">宣言メモ</Badge>}</div><p className="mt-1 truncate text-xs text-stone-500" title={context.relativePath}>{context.relativePath}</p></div><Button variant="quiet" size="icon" aria-label={`${context.fileName}を外す`} onClick={() => onRemove(selectedContextKey(context))}><X size={15} /></Button></div>
            <div className="mt-3 flex flex-wrap items-center justify-between gap-2">{context.sourceKind === "canonical_memo" ? <p className="rounded-lg bg-[#e5f1ea] px-2.5 py-1.5 text-xs font-medium text-moss">正典・参照として固定</p> : <div className="flex rounded-xl bg-stone-100 p-1"><RoleButton active={context.role === "reference"} onClick={() => onRole(selectedContextKey(context), "reference")}>参照</RoleButton><RoleButton active={context.role === "negative"} onClick={() => onRole(selectedContextKey(context), "negative")}>ネガティブ</RoleButton></div>}<div className="flex"><Button variant="quiet" size="icon" aria-label="上へ" disabled={index === 0} onClick={() => onMove(index, -1)}><ArrowUp size={15} /></Button><Button variant="quiet" size="icon" aria-label="下へ" disabled={index === selected.length - 1} onClick={() => onMove(index, 1)}><ArrowDown size={15} /></Button></div></div>
            <details className="mt-3 rounded-xl border border-stone-200 bg-white px-3 py-2"><summary className="cursor-pointer text-xs font-medium text-stone-600">読み込んだ本文を見る</summary><pre className="mt-3 max-h-48 overflow-auto whitespace-pre-wrap break-words border-t border-stone-100 pt-3 font-mono text-xs leading-5 text-stone-700">{context.content}</pre></details>
          </article>
        ))}
      </div>
    </Card>
  );
}

function RoleButton({ active, onClick, children }: { active: boolean; onClick: () => void; children: string }) {
  return <button onClick={onClick} className={`rounded-lg px-2.5 py-1.5 text-xs font-medium transition ${active ? "bg-white text-moss shadow-sm" : "text-stone-500 hover:text-stone-700"}`}>{children}</button>;
}

function ImagePanel({ files, preview, loadingPath, onPreview }: { files: FileEntry[]; preview: ImagePreview | null; loadingPath: string | null; onPreview: (file: FileEntry) => void }) {
  if (files.length === 0) return null;
  return (
    <Card className="mt-5 overflow-hidden">
      <div className="border-b border-stone-100 px-5 py-4"><div className="flex items-center gap-2"><ImageIcon className="text-moss" size={17} /><h2 className="text-sm font-semibold">画像資料（ローカル表示のみ）</h2></div><p className="mt-1 text-xs text-stone-500">PNG／JPGはここで確認できます。AIへは送信しません。</p></div>
      <div className="grid gap-4 p-4 lg:grid-cols-[minmax(0,1fr)_360px]">
        <div className="grid max-h-72 grid-cols-2 gap-2 overflow-y-auto sm:grid-cols-3 xl:grid-cols-4">
          {files.map((file) => <button key={file.relative_path} onClick={() => onPreview(file)} className="flex min-w-0 items-center gap-2 rounded-xl border border-stone-200 bg-[#fcfbf8] px-3 py-3 text-left text-sm hover:border-moss/40 hover:bg-white"><FileImage className="shrink-0 text-moss" size={17} /><span className="min-w-0"><span className="block truncate font-medium">{file.file_name}</span><span className="block truncate text-xs text-stone-500">{formatBytes(file.size_bytes)}</span></span>{loadingPath === file.relative_path && <LoaderCircle className="ml-auto shrink-0 animate-spin text-moss" size={15} />}</button>)}
        </div>
        <div className="min-h-48 rounded-2xl border border-dashed border-stone-300 bg-stone-50 p-3">
          {preview ? <div><img className="mx-auto max-h-56 max-w-full rounded-xl object-contain" src={preview.data_url} alt={preview.relative_path} /><p className="mt-3 truncate text-xs font-medium text-stone-700">{preview.relative_path}</p><p className="mt-1 text-xs text-stone-500">元画像 {preview.source_width} × {preview.source_height} · 表示用 {preview.preview_width} × {preview.preview_height}</p></div> : <div className="grid min-h-40 place-items-center text-center text-xs leading-5 text-stone-500"><span>画像を選ぶと、縮小したローカルプレビューを表示します。</span></div>}
        </div>
      </div>
    </Card>
  );
}

function LimitDialog({ scannedCount, scannedBytes, onSettings, onExclusions, onClose }: { scannedCount: number; scannedBytes: number; onSettings: () => void; onExclusions: () => void; onClose: () => void }) {
  return <div className="fixed inset-0 z-20 grid place-items-center bg-stone-950/25 p-5"><Card className="w-full max-w-md p-6"><div className="grid h-10 w-10 place-items-center rounded-2xl bg-[#f0ece4] text-moss"><FolderCog size={19} /></div><h2 className="mt-4 text-lg font-semibold">探索はいったんここまで</h2><p className="mt-2 text-sm leading-6 text-stone-600">見つけた候補は {scannedCount}件、{formatBytes(scannedBytes)} です。フォルダが大きいため、必要以上に探し続けないよう止めています。</p><div className="mt-5 grid gap-2"><Button onClick={onSettings}><SlidersHorizontal size={16} />上限を調整する</Button><Button variant="outline" onClick={onExclusions}><FolderCog size={16} />除外フォルダを選ぶ</Button><Button variant="ghost" onClick={onClose}>このまま確認する</Button></div></Card></div>;
}

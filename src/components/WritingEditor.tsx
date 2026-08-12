import { EditorState } from "@codemirror/state";
import { invoke } from "@tauri-apps/api/core";
import { defaultKeymap, history, historyKeymap, redo, redoDepth, undo, undoDepth } from "@codemirror/commands";
import { highlightSelectionMatches, searchKeymap } from "@codemirror/search";
import {
  crosshairCursor,
  drawSelection,
  dropCursor,
  EditorView,
  highlightActiveLine,
  highlightActiveLineGutter,
  highlightSpecialChars,
  keymap,
  lineNumbers,
  rectangularSelection,
} from "@codemirror/view";
import { Clipboard, FileDiff, FilePlus2, FileText, Languages, LoaderCircle, Quote, Redo2, Save, Trash2, Undo2, X } from "lucide-react";
import { useEffect, useRef, useState, type FormEvent } from "react";

import type { EditorLineCommandRequest } from "../lib/editorLineCommands";
import { SENDABLE_ANTHROPIC_MODELS } from "../lib/anthropicModels";
import { SENDABLE_GEMINI_MODELS } from "../lib/geminiModels";
import { SENDABLE_OPENAI_MODELS } from "../lib/openaiModels";
import { SENDABLE_QWEN_MODELS } from "../lib/qwenModels";
import { SENDABLE_XAI_MODELS } from "../lib/xaiModels";
import type { EditorFile, EditorWorkspaceView, HeldText, JoyoValidation, LocalProviderStatus, ProjectScan, QwenWorkspaceStatus, RomajiConversionResult } from "../types";
import { Badge } from "./ui/badge";
import { Button } from "./ui/button";
import { Card } from "./ui/card";

interface WritingEditorProps {
  project: ProjectScan;
  file: EditorFile | null;
  documentKey: number;
  content: string;
  dirty: boolean;
  busy: string | null;
  conflict: boolean;
  activeWorkspaceView: EditorWorkspaceView;
  heldText: HeldText | null;
  heldTextDocumentKey: number;
  lineCommandRequest: EditorLineCommandRequest | null;
  localProvider: LocalProviderStatus | null;
  apiKeySaved: Record<string, boolean>;
  qwenWorkspace: QwenWorkspaceStatus | null;
  onWorkspaceViewChange: (view: EditorWorkspaceView) => void;
  onClearHeldText: () => void;
  onHeldTextChange: (content: string) => void;
  onHeldTextLimitExceeded: () => void;
  onHeldTextApplied: (replacedSelection: boolean) => void;
  onHeldTextApplyError: (message: string) => void;
  onQuoteHeldTextToUserInput: () => void;
  onConversionError: (message: string) => void;
  onConversionNotice: (message: string) => void;
  onConversionBusyChange: (busy: boolean) => void;
  onContentChange: (content: string, lineCount: number) => void;
  onSave: () => void;
  onClose: () => void;
  onReloadConfirmed: () => void;
  onCreate: (directory: string, fileName: string, extension: "md" | "txt") => Promise<boolean>;
}

const CONVERSION_REMOTE_PROVIDERS = [
  { id: "openai", name: "OpenAI", models: SENDABLE_OPENAI_MODELS },
  { id: "xai", name: "xAI", models: SENDABLE_XAI_MODELS },
  { id: "alibaba_model_studio", name: "Alibaba Cloud Model Studio", models: SENDABLE_QWEN_MODELS },
  { id: "google_gemini", name: "Google Gemini", models: SENDABLE_GEMINI_MODELS },
  { id: "anthropic_claude", name: "Anthropic Claude", models: SENDABLE_ANTHROPIC_MODELS },
] as const;

function tokenSummary(result: RomajiConversionResult) {
  const usage = result.provider_response;
  const parts = [
    usage.input_tokens === null ? null : `input ${usage.input_tokens}`,
    usage.output_tokens === null ? null : `output ${usage.output_tokens}`,
    usage.reasoning_tokens === null ? null : `reasoning ${usage.reasoning_tokens}`,
    usage.total_tokens === null ? null : `total ${usage.total_tokens}`,
  ].filter(Boolean);
  return parts.length > 0 ? `Token: ${parts.join(" / ")}` : "Token: 不明";
}

export function WritingEditor({
  project,
  file,
  documentKey,
  content,
  dirty,
  busy,
  conflict,
  activeWorkspaceView,
  heldText,
  heldTextDocumentKey,
  lineCommandRequest,
  localProvider,
  apiKeySaved,
  qwenWorkspace,
  onWorkspaceViewChange,
  onClearHeldText,
  onHeldTextChange,
  onHeldTextLimitExceeded,
  onHeldTextApplied,
  onHeldTextApplyError,
  onQuoteHeldTextToUserInput,
  onConversionError,
  onConversionNotice,
  onConversionBusyChange,
  onContentChange,
  onSave,
  onClose,
  onReloadConfirmed,
  onCreate,
}: WritingEditorProps) {
  const editorHost = useRef<HTMLDivElement>(null);
  const editorViewRef = useRef<EditorView | null>(null);
  const heldEditorHost = useRef<HTMLDivElement>(null);
  const heldEditorViewRef = useRef<EditorView | null>(null);
  const onContentChangeRef = useRef(onContentChange);
  const onHeldTextChangeRef = useRef(onHeldTextChange);
  const onHeldTextLimitExceededRef = useRef(onHeldTextLimitExceeded);
  const [cursorLine, setCursorLine] = useState(1);
  const [lineCount, setLineCount] = useState(file?.line_count ?? 1);
  const [directory, setDirectory] = useState("");
  const [fileName, setFileName] = useState("");
  const [extension, setExtension] = useState<"md" | "txt">("md");
  const [confirmReload, setConfirmReload] = useState(false);
  const [confirmClearHeldText, setConfirmClearHeldText] = useState(false);
  const [heldCanUndo, setHeldCanUndo] = useState(false);
  const [heldCanRedo, setHeldCanRedo] = useState(false);
  const [editorSelectionCount, setEditorSelectionCount] = useState(1);
  const [editorHasSelection, setEditorHasSelection] = useState(false);
  const [conversionProvider, setConversionProvider] = useState("lm_studio");
  const [conversionModelId, setConversionModelId] = useState("");
  const [conversionBusy, setConversionBusy] = useState(false);
  const [conversionValidationBusy, setConversionValidationBusy] = useState(false);
  const [remoteConfirmation, setRemoteConfirmation] = useState(false);
  const conversionValidationSequence = useRef(0);
  const conversionRequestSequence = useRef(0);
  const [conversionDraft, setConversionDraft] = useState<{
    projectRoot: string;
    relativePath: string;
    from: number;
    to: number;
    sourceText: string;
    sourceDocumentText: string;
    candidateText: string;
    result: RomajiConversionResult;
    validation: JoyoValidation;
  } | null>(null);

  useEffect(() => {
    onContentChangeRef.current = onContentChange;
  }, [onContentChange]);

  useEffect(() => {
    onHeldTextChangeRef.current = onHeldTextChange;
    onHeldTextLimitExceededRef.current = onHeldTextLimitExceeded;
  }, [onHeldTextChange, onHeldTextLimitExceeded]);

  useEffect(() => {
    if (!conflict) setConfirmReload(false);
  }, [conflict]);

  useEffect(() => {
    onConversionBusyChange(conversionBusy);
    return () => {
      if (conversionBusy) onConversionBusyChange(false);
    };
  }, [conversionBusy, onConversionBusyChange]);

  useEffect(() => {
    conversionRequestSequence.current += 1;
    conversionValidationSequence.current += 1;
    setConversionDraft(null);
    setRemoteConfirmation(false);
  }, [project.root_path]);

  useEffect(() => {
    if (conversionProvider !== "lm_studio") return;
    const models = localProvider?.models ?? [];
    if (models.some((model) => model.id === conversionModelId)) return;
    const preferred = models.find((model) => /qwen[\s/_-]*3\.5[\s/_-]*9b/i.test(`${model.id} ${model.display_name}`))
      ?? models[0];
    setConversionModelId(preferred?.id ?? "");
  }, [conversionModelId, conversionProvider, localProvider]);

  useEffect(() => {
    setRemoteConfirmation(false);
  }, [conversionProvider, conversionModelId]);

  useEffect(() => {
    if (!conversionDraft) return;
    const sequence = ++conversionValidationSequence.current;
    setConversionValidationBusy(true);
    const timer = window.setTimeout(() => {
      void invoke<JoyoValidation>("validate_joyo_kanji", { text: conversionDraft.candidateText })
        .then((validation) => {
          if (conversionValidationSequence.current !== sequence) return;
          setConversionDraft((current) => current ? { ...current, validation } : current);
        })
        .catch((validationError) => {
          if (conversionValidationSequence.current !== sequence) return;
          onConversionError(`常用漢字検査を完了できませんでした: ${String(validationError).replace(/^Error: /, "")}`);
        })
        .finally(() => {
          if (conversionValidationSequence.current === sequence) setConversionValidationBusy(false);
        });
    }, 120);
    return () => window.clearTimeout(timer);
  }, [conversionDraft?.candidateText, onConversionError]);

  useEffect(() => {
    setConfirmClearHeldText(false);
  }, [heldText?.sourceMessageId]);

  useEffect(() => {
    if (!file || !editorHost.current) return;
    setCursorLine(1);
    setLineCount(content.split("\n").length);
    setEditorSelectionCount(1);
    setEditorHasSelection(false);
    const state = EditorState.create({
      doc: content,
      extensions: [
        lineNumbers(),
        highlightActiveLineGutter(),
        highlightSpecialChars(),
        history(),
        drawSelection(),
        dropCursor(),
        EditorState.allowMultipleSelections.of(true),
        rectangularSelection(),
        crosshairCursor(),
        highlightActiveLine(),
        highlightSelectionMatches(),
        keymap.of([...defaultKeymap, ...searchKeymap, ...historyKeymap]),
        EditorView.lineWrapping,
        EditorView.theme({
          "&": { height: "100%", backgroundColor: "#fffdf9", color: "#292824" },
          ".cm-scroller": { minHeight: "420px", fontFamily: "ui-monospace, SFMono-Regular, Menlo, monospace" },
          ".cm-content": { padding: "18px 8px", caretColor: "#416255" },
          ".cm-gutters": { backgroundColor: "#f7f4ee", color: "#8b877f", borderRight: "1px solid #e7e2d9" },
          ".cm-activeLine, .cm-activeLineGutter": { backgroundColor: "#eef5f0" },
          "&.cm-focused": { outline: "none" },
          "&.cm-focused .cm-selectionBackground, ::selection": { backgroundColor: "#cfe0d4" },
        }),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) {
            onContentChangeRef.current(update.state.doc.toString(), update.state.doc.lines);
            setLineCount(update.state.doc.lines);
          }
          if (update.docChanged || update.selectionSet) {
            setCursorLine(update.state.doc.lineAt(update.state.selection.main.head).number);
            setEditorSelectionCount(update.state.selection.ranges.length);
            setEditorHasSelection(!update.state.selection.main.empty);
          }
        }),
      ],
    });
    const view = new EditorView({ state, parent: editorHost.current });
    editorViewRef.current = view;
    return () => {
      if (editorViewRef.current === view) editorViewRef.current = null;
      view.destroy();
    };
  }, [documentKey]);

  useEffect(() => {
    if (!heldText || !heldEditorHost.current) return;
    setHeldCanUndo(false);
    setHeldCanRedo(false);
    const state = EditorState.create({
      doc: heldText.content,
      extensions: [
        history(),
        drawSelection(),
        dropCursor(),
        highlightActiveLine(),
        highlightSelectionMatches(),
        keymap.of([...defaultKeymap, ...searchKeymap, ...historyKeymap]),
        EditorState.transactionFilter.of((transaction) => {
          if (!transaction.docChanged) return transaction;
          if (new TextEncoder().encode(transaction.newDoc.toString()).length <= 5_000_000) return transaction;
          window.setTimeout(() => onHeldTextLimitExceededRef.current(), 0);
          return [];
        }),
        EditorView.lineWrapping,
        EditorView.theme({
          "&": { minHeight: "320px", backgroundColor: "#fffdf9", color: "#292824" },
          ".cm-scroller": { maxHeight: "520px", minHeight: "320px", fontFamily: "ui-sans-serif, system-ui, sans-serif" },
          ".cm-content": { padding: "18px 12px", caretColor: "#416255", lineHeight: "1.75" },
          ".cm-activeLine": { backgroundColor: "#f6faf7" },
          "&.cm-focused": { outline: "none" },
          "&.cm-focused .cm-selectionBackground, ::selection": { backgroundColor: "#cfe0d4" },
        }),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) onHeldTextChangeRef.current(update.state.doc.toString());
          if (update.docChanged || update.selectionSet) {
            setHeldCanUndo(undoDepth(update.state) > 0);
            setHeldCanRedo(redoDepth(update.state) > 0);
          }
        }),
      ],
    });
    const view = new EditorView({ state, parent: heldEditorHost.current });
    heldEditorViewRef.current = view;
    return () => {
      if (heldEditorViewRef.current === view) heldEditorViewRef.current = null;
      view.destroy();
    };
  }, [heldTextDocumentKey, heldText?.sourceMessageId]);

  function undoHeldText() {
    const view = heldEditorViewRef.current;
    if (!view) return;
    undo(view);
    view.focus();
  }

  function redoHeldText() {
    const view = heldEditorViewRef.current;
    if (!view) return;
    redo(view);
    view.focus();
  }

  const conversionModels = conversionProvider === "lm_studio"
    ? (localProvider?.models ?? []).map((model) => ({ id: model.id, name: model.display_name }))
    : (CONVERSION_REMOTE_PROVIDERS.find((provider) => provider.id === conversionProvider)?.models ?? []);
  const conversionIsRemote = conversionProvider !== "lm_studio";
  const conversionProviderReady = conversionProvider === "lm_studio"
    ? Boolean(localProvider?.available && localProvider.models.some((model) => model.id === conversionModelId))
    : conversionProvider === "alibaba_model_studio"
      ? Boolean(apiKeySaved[conversionProvider] && qwenWorkspace?.configured && conversionModels.some((model) => model.id === conversionModelId))
      : Boolean(apiKeySaved[conversionProvider] && conversionModels.some((model) => model.id === conversionModelId));

  function changeConversionProvider(providerId: string) {
    setConversionProvider(providerId);
    if (providerId === "lm_studio") {
      const models = localProvider?.models ?? [];
      const preferred = models.find((model) => /qwen[\s/_-]*3\.5[\s/_-]*9b/i.test(`${model.id} ${model.display_name}`))
        ?? models[0];
      setConversionModelId(preferred?.id ?? "");
      return;
    }
    const provider = CONVERSION_REMOTE_PROVIDERS.find((item) => item.id === providerId);
    setConversionModelId(provider?.models[0]?.id ?? "");
  }

  async function createRomajiConversionCandidate(remoteConfirmed = false) {
    const view = editorViewRef.current;
    if (!file || !view) {
      onConversionError("本文Editorでファイルを一件開いてから、変換する範囲を選択してください。");
      return;
    }
    if (view.state.selection.ranges.length !== 1) {
      onConversionError("複数選択は変換できません。選択範囲を一つにしてください。");
      return;
    }
    const { from, to } = view.state.selection.main;
    if (from === to) {
      onConversionError("変換するローマ字本文を一範囲だけ選択してください。");
      return;
    }
    const sourceText = view.state.doc.sliceString(from, to);
    if ([...sourceText].length > 5_000) {
      onConversionError("ローマ字→日本語変換は一回5,000文字までです。選択範囲を小さくしてください。");
      return;
    }
    if (!conversionProviderReady) {
      onConversionError(conversionProvider === "lm_studio"
        ? "LM Studioで変換用Modelを読み込み、Provider欄の状態を更新してください。REMOTEへは自動で切り替えません。"
        : "選択したREMOTE ProviderのAPIキー・Model設定をProvider欄で確認してください。");
      return;
    }
    if (conversionIsRemote && !remoteConfirmed) {
      setRemoteConfirmation(true);
      onWorkspaceViewChange("diff");
      return;
    }

    const frozen = {
      projectRoot: project.root_path,
      relativePath: file.relative_path,
      from,
      to,
      sourceText,
      sourceDocumentText: view.state.doc.toString(),
    };
    const requestSequence = ++conversionRequestSequence.current;
    setRemoteConfirmation(false);
    setConversionBusy(true);
    try {
      const result = await invoke<RomajiConversionResult>("convert_romaji_selection", {
        request: {
          source_text: sourceText,
          provider: conversionProvider,
          model_id: conversionModelId,
          remote_confirmed: conversionIsRemote && remoteConfirmed,
        },
      });
      if (conversionRequestSequence.current !== requestSequence) return;
      setConversionDraft({
        ...frozen,
        candidateText: result.candidate_text,
        result,
        validation: result.joyo_validation,
      });
      onWorkspaceViewChange("diff");
      onConversionNotice("変換候補を受け取りました。Diffで編集・常用漢字検査を確認してから、明示的に本文へ反映してください。");
    } catch (conversionError) {
      if (conversionRequestSequence.current === requestSequence) {
        onConversionError(String(conversionError).replace(/^Error: /, ""));
      }
    } finally {
      if (conversionRequestSequence.current === requestSequence) setConversionBusy(false);
    }
  }

  async function applyRomajiConversionCandidate() {
    const view = editorViewRef.current;
    if (!conversionDraft || !file || !view) {
      onConversionError("反映できる変換候補と本文Editorがそろっていません。");
      return;
    }
    if (!conversionDraft.candidateText.trim()) {
      onConversionError("空の変換候補は本文へ反映できません。");
      return;
    }

    setConversionValidationBusy(true);
    try {
      const validation = await invoke<JoyoValidation>("validate_joyo_kanji", { text: conversionDraft.candidateText });
      setConversionDraft((current) => current ? { ...current, validation } : current);
      if (!validation.valid) {
        onConversionError(`常用漢字外の文字（${validation.unsupported_kanji.join("、")}）が残っています。候補を編集してから反映してください。`);
        return;
      }
      const currentDocumentText = view.state.doc.toString();
      if (project.root_path !== conversionDraft.projectRoot
        || file.relative_path !== conversionDraft.relativePath
        || currentDocumentText !== conversionDraft.sourceDocumentText
        || view.state.doc.sliceString(conversionDraft.from, conversionDraft.to) !== conversionDraft.sourceText) {
        onConversionError("変換開始後にProject・ファイル・本文のいずれかが変わったため反映を止めました。現在の本文は変更していません。範囲を選び直して再変換してください。");
        return;
      }
      const nextContent = `${currentDocumentText.slice(0, conversionDraft.from)}${conversionDraft.candidateText}${currentDocumentText.slice(conversionDraft.to)}`;
      if (new TextEncoder().encode(nextContent).length > 5_000_000) {
        onConversionError("反映後の本文が5MBを超えるため、本文を変更しませんでした。");
        return;
      }
      const cursor = conversionDraft.from + conversionDraft.candidateText.length;
      view.dispatch({
        changes: { from: conversionDraft.from, to: conversionDraft.to, insert: conversionDraft.candidateText },
        selection: { anchor: cursor },
        scrollIntoView: true,
      });
      onWorkspaceViewChange("document");
      onConversionNotice("変換候補を選択範囲へ反映しました。本文は未保存で、⌘Z一回で元へ戻せます。変換候補はDiffに残しています。");
      window.setTimeout(() => view.focus(), 0);
    } catch (validationError) {
      onConversionError(`常用漢字検査を完了できなかったため反映を止めました: ${String(validationError).replace(/^Error: /, "")}`);
    } finally {
      setConversionValidationBusy(false);
    }
  }

  function applyHeldTextToDocument() {
    const view = editorViewRef.current;
    if (!file || !heldText || !view) {
      onHeldTextApplyError("本文Editorでファイルを一件開いてから反映してください。");
      return;
    }
    if (view.state.selection.ranges.length !== 1) {
      onHeldTextApplyError("複数選択には反映できません。選択を一つにしてから試してください。");
      return;
    }

    const { from, to } = view.state.selection.main;
    const nextContent = `${view.state.doc.sliceString(0, from)}${heldText.content}${view.state.doc.sliceString(to)}`;
    if (new TextEncoder().encode(nextContent).length > 5_000_000) {
      onHeldTextApplyError("反映後の本文が5MBを超えるため、本文を変更しませんでした。");
      return;
    }

    const replacedSelection = from !== to;
    const cursor = from + heldText.content.length;
    view.dispatch({
      changes: { from, to, insert: heldText.content },
      selection: { anchor: cursor },
      scrollIntoView: true,
    });
    onWorkspaceViewChange("document");
    onHeldTextApplied(replacedSelection);
    window.setTimeout(() => view.focus(), 0);
  }

  useEffect(() => {
    const view = editorViewRef.current;
    if (!lineCommandRequest || !view) return;
    const doc = view.state.doc;
    let anchor: number;
    let head: number;

    switch (lineCommandRequest.command.kind) {
      case "go_to_line": {
        if (lineCommandRequest.command.line > doc.lines) return;
        anchor = doc.line(lineCommandRequest.command.line).from;
        head = anchor;
        break;
      }
      case "select_line_range": {
        if (lineCommandRequest.command.startLine > lineCommandRequest.command.endLine
          || lineCommandRequest.command.endLine > doc.lines) return;
        anchor = doc.line(lineCommandRequest.command.startLine).from;
        head = doc.line(lineCommandRequest.command.endLine).to;
        break;
      }
      case "select_all":
        anchor = 0;
        head = doc.length;
        break;
      case "go_to_start":
        anchor = 0;
        head = 0;
        break;
      case "go_to_end":
        anchor = doc.length;
        head = doc.length;
        break;
    }

    view.dispatch({
      selection: { anchor, head },
      effects: EditorView.scrollIntoView(head, { y: "center" }),
    });
    view.focus();
  }, [lineCommandRequest]);

  async function createFile(event: FormEvent) {
    event.preventDefault();
    if (!fileName.trim()) return;
    const created = await onCreate(directory, fileName, extension);
    if (created) setFileName("");
  }

  const availableDirectories = project.directories.filter((folder) => (
    !project.excluded_folders.some((excluded) => folder === excluded || folder.startsWith(`${excluded}/`))
  ));

  return (
    <Card id="writing-editor" className="mt-5 overflow-hidden">
      <div className="border-b border-stone-100 bg-[#fbfaf7] px-5 py-4">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div>
            <div className="flex flex-wrap items-center gap-2">
              <h2 className="text-base font-semibold">執筆Workspace</h2>
              <Badge>{activeWorkspaceView === "document" ? "本文" : activeWorkspaceView === "diff" ? "変換Diff" : "一時保持"}</Badge>
              {activeWorkspaceView === "document" && file && <Badge className={dirty ? "bg-amber-100 text-amber-900" : "bg-[#e5f1ea] text-moss"}>{dirty ? "未保存" : "保存済み"}</Badge>}
              {activeWorkspaceView === "held_text" && heldText && <Badge className="bg-[#e5f1ea] text-moss">{heldText.content === heldText.originalContent ? "保持中" : "編集済み"}</Badge>}
            </div>
            <p className="mt-1 text-xs leading-5 text-stone-500">{activeWorkspaceView === "document"
              ? "保存済みの.md／.txtだけがContext候補になります。Editorの未保存内容はAIへ送りません。"
              : activeWorkspaceView === "diff"
                ? "ローマ字変換候補はメモリ内だけにあり、明示反映するまで本文を変更しません。"
                : "保持文章はこの画面のメモリ内だけにあり、Project・履歴・Contextへ保存しません。"}</p>
          </div>
          {activeWorkspaceView === "document" && file && (
            <div className="flex flex-wrap gap-2">
              <Button variant="quiet" size="sm" disabled={busy !== null} onClick={onClose}><X size={14} />閉じる</Button>
              <Button size="sm" disabled={!dirty || busy !== null} onClick={onSave}>
                {busy === "save" ? <LoaderCircle className="animate-spin" size={14} /> : <Save size={14} />}
                保存
              </Button>
            </div>
          )}
        </div>
      </div>

      <div className="flex border-b border-stone-200 bg-white px-4 pt-2" role="tablist" aria-label="執筆Workspace表示">
        <button
          type="button"
          role="tab"
          aria-selected={activeWorkspaceView === "diff"}
          className={`flex items-center gap-2 rounded-t-xl border-b-2 px-4 py-2.5 text-sm font-medium ${activeWorkspaceView === "diff" ? "border-moss bg-[#f5f8f5] text-moss" : "border-transparent text-stone-500 hover:bg-stone-50"}`}
          onClick={() => onWorkspaceViewChange("diff")}
        >
          <FileDiff size={15} />Diff{conversionDraft ? <span className="h-2 w-2 rounded-full bg-moss" aria-label="変換候補あり" /> : null}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={activeWorkspaceView === "document"}
          className={`flex items-center gap-2 rounded-t-xl border-b-2 px-4 py-2.5 text-sm font-medium ${activeWorkspaceView === "document" ? "border-moss bg-[#f5f8f5] text-moss" : "border-transparent text-stone-500 hover:bg-stone-50"}`}
          onClick={() => onWorkspaceViewChange("document")}
        >
          <FileText size={15} />本文
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={activeWorkspaceView === "held_text"}
          className={`flex items-center gap-2 rounded-t-xl border-b-2 px-4 py-2.5 text-sm font-medium ${activeWorkspaceView === "held_text" ? "border-moss bg-[#f5f8f5] text-moss" : "border-transparent text-stone-500 hover:bg-stone-50"}`}
          onClick={() => onWorkspaceViewChange("held_text")}
        >
          <Clipboard size={15} />保持文章{heldText ? <span className="h-2 w-2 rounded-full bg-moss" aria-label="保持文章あり" /> : null}
        </button>
      </div>

      <div className={activeWorkspaceView === "document" ? "" : "hidden"} role="tabpanel">
        <form onSubmit={(event) => void createFile(event)} className="flex flex-wrap items-end gap-2 border-b border-stone-100 px-4 py-3">
          <label className="grid min-w-52 flex-1 gap-1 text-xs font-medium text-stone-600">作成先
            <select value={directory} onChange={(event) => setDirectory(event.target.value)} className="rounded-xl border border-stone-200 bg-white px-3 py-2 text-sm outline-none focus:border-moss">
              <option value="">Projectルート</option>
              {availableDirectories.map((folder) => <option key={folder} value={folder}>{folder}</option>)}
            </select>
          </label>
          <label className="grid min-w-48 flex-[1.5] gap-1 text-xs font-medium text-stone-600">ファイル名
            <input value={fileName} onChange={(event) => setFileName(event.target.value)} maxLength={120} placeholder="例: chapter-01" className="rounded-xl border border-stone-200 bg-white px-3 py-2 text-sm outline-none focus:border-moss" />
          </label>
          <label className="grid gap-1 text-xs font-medium text-stone-600">拡張子
            <select value={extension} onChange={(event) => setExtension(event.target.value as "md" | "txt")} className="rounded-xl border border-stone-200 bg-white px-3 py-2 text-sm outline-none focus:border-moss">
              <option value="md">.md</option>
              <option value="txt">.txt</option>
            </select>
          </label>
          <Button type="submit" variant="secondary" disabled={!fileName.trim() || busy !== null}>
            {busy === "create" ? <LoaderCircle className="animate-spin" size={15} /> : <FilePlus2 size={15} />}
            新規作成
          </Button>
        </form>

        {conflict && (
          <div className="flex flex-wrap items-center justify-between gap-3 border-b border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-950">
            <p>{confirmReload
              ? "編集中の未保存内容を破棄して、外部版を再読込みしますか？"
              : "外部変更を検出したため上書きを止めました。編集中の文章はこの画面に保持しています。"}</p>
            <div className="flex flex-wrap gap-2">
              {confirmReload ? (
                <>
                  <Button type="button" variant="quiet" size="sm" disabled={busy !== null} onClick={() => setConfirmReload(false)}>やめる</Button>
                  <Button type="button" variant="outline" size="sm" disabled={busy !== null} onClick={onReloadConfirmed}>破棄して再読込み</Button>
                </>
              ) : (
                <Button type="button" variant="outline" size="sm" disabled={busy !== null} onClick={() => setConfirmReload(true)}>外部版を再読込み</Button>
              )}
            </div>
          </div>
        )}

        {!file ? (
          <div className="grid min-h-72 place-items-center px-6 py-12 text-center">
            <div><FilePlus2 className="mx-auto text-stone-300" size={34} /><h3 className="mt-3 text-sm font-semibold">編集するファイルを選ぶ</h3><p className="mt-2 text-xs leading-5 text-stone-500">上の新規作成、またはテキスト資料一覧の「編集」から一件だけ開きます。</p></div>
          </div>
        ) : (
          <>
            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-stone-100 px-4 py-2 text-xs text-stone-500">
              <p className="min-w-0 truncate font-mono" title={file.relative_path}>{file.relative_path}</p>
              <div className="flex flex-wrap items-center justify-end gap-2">
                <p className="shrink-0">現在 L{cursorLine} · 全{lineCount}行 · {(new TextEncoder().encode(content).length / 1_000).toFixed(1)} KB</p>
                <Button
                  type="button"
                  variant="secondary"
                  size="sm"
                  disabled={conversionBusy || editorSelectionCount !== 1 || !editorHasSelection}
                  title={editorSelectionCount !== 1 ? "複数選択は変換できません" : !editorHasSelection ? "変換する範囲を選択してください" : undefined}
                  onClick={() => void createRomajiConversionCandidate()}
                >
                  {conversionBusy ? <LoaderCircle className="animate-spin" size={14} /> : <Languages size={14} />}
                  選択を日本語へ
                </Button>
              </div>
            </div>
            <div ref={editorHost} className="min-h-[460px]" />
            <div className="border-t border-stone-100 px-4 py-2 text-[11px] leading-5 text-stone-500">⌘S 保存 · ⌘F 検索 · ⌘Z Undo · ⇧⌘Z Redo · ⌘K 行操作。自動保存はしません。</div>
          </>
        )}
      </div>

      <div className={activeWorkspaceView === "diff" ? "" : "hidden"} role="tabpanel">
        <div className="border-b border-stone-100 bg-[#fbfaf7] p-4">
          <div className="flex flex-wrap items-end gap-3">
            <label className="grid min-w-56 flex-1 gap-1 text-xs font-medium text-stone-600">
              変換Provider
              <select
                value={conversionProvider}
                disabled={conversionBusy}
                onChange={(event) => changeConversionProvider(event.target.value)}
                className="rounded-xl border border-stone-200 bg-white px-3 py-2 text-sm outline-none focus:border-moss"
              >
                <option value="lm_studio">LM Studio（LOCAL・推奨）</option>
                {CONVERSION_REMOTE_PROVIDERS.map((provider) => <option key={provider.id} value={provider.id}>{provider.name}（REMOTE）</option>)}
              </select>
            </label>
            <label className="grid min-w-64 flex-[1.4] gap-1 text-xs font-medium text-stone-600">
              変換Model
              <select
                value={conversionModelId}
                disabled={conversionBusy || conversionModels.length === 0}
                onChange={(event) => setConversionModelId(event.target.value)}
                className="rounded-xl border border-stone-200 bg-white px-3 py-2 text-sm outline-none focus:border-moss"
              >
                {conversionModels.length === 0 ? <option value="">利用可能なModelなし</option> : conversionModels.map((model) => <option key={model.id} value={model.id}>{model.name}</option>)}
              </select>
            </label>
            <Button
              type="button"
              variant="secondary"
              disabled={conversionBusy || !conversionProviderReady || !file || editorSelectionCount !== 1 || !editorHasSelection}
              onClick={() => void createRomajiConversionCandidate()}
            >
              {conversionBusy ? <LoaderCircle className="animate-spin" size={15} /> : <Languages size={15} />}
              選択から候補を作る
            </Button>
          </div>
          <p className={`mt-2 text-xs leading-5 ${conversionProviderReady ? "text-moss" : "text-amber-800"}`}>
            {conversionProviderReady
              ? `${conversionIsRemote ? "REMOTE" : "LOCAL"}の変換先を利用できます。通常会話のProvider／Model設定は変更しません。`
              : conversionProvider === "lm_studio"
                ? "読み込み済みLOCAL Modelがありません。LM StudioでModelを読み込み、Provider欄から状態を更新してください。REMOTEへは自動昇格しません。"
                : "このREMOTE Providerを使うには、Provider欄でAPIキーなどの準備が必要です。"}
          </p>
          {conversionIsRemote && (
            <div className="mt-3 rounded-xl border border-amber-200 bg-amber-50 px-4 py-3 text-xs leading-5 text-amber-950">
              <p>REMOTE AIへ選択文章を送ります。Providerによって料金が発生する場合があります。確定料金はProviderのダッシュボードで確認してください。</p>
              {remoteConfirmation && (
                <div className="mt-3 flex flex-wrap items-center gap-2">
                  <span className="font-medium">この送信先で変換を開始しますか？</span>
                  <Button type="button" variant="quiet" size="sm" onClick={() => setRemoteConfirmation(false)}>やめる</Button>
                  <Button type="button" variant="outline" size="sm" disabled={conversionBusy || !conversionProviderReady} onClick={() => void createRomajiConversionCandidate(true)}>案内を確認して送信</Button>
                </div>
              )}
            </div>
          )}
        </div>

        {!conversionDraft ? (
          <div className="grid min-h-[360px] place-items-center px-6 py-12 text-center">
            <div><FileDiff className="mx-auto text-stone-300" size={34} /><h3 className="mt-3 text-sm font-semibold">変換候補はありません</h3><p className="mt-2 max-w-lg text-xs leading-5 text-stone-500">本文でローマ字を一範囲だけ選び、「選択を日本語へ」を押します。送るのは固定の変換指示と選択文章だけで、前後本文・Context・Thread・Project System Promptは送りません。</p></div>
          </div>
        ) : (
          <div className="p-4">
            <div className="flex flex-wrap items-start justify-between gap-3 rounded-xl border border-[#cddfd2] bg-[#f6faf7] p-4">
              <div className="min-w-0">
                <div className="flex flex-wrap items-center gap-2">
                  <Badge className="bg-white text-moss">{conversionDraft.result.provider_target.provider}</Badge>
                  <span className="text-xs font-semibold text-moss">{conversionDraft.result.provider_target.model_name} / {conversionDraft.result.provider_target.model_id}</span>
                </div>
                <p className="mt-2 truncate font-mono text-xs text-stone-600" title={conversionDraft.relativePath}>{conversionDraft.relativePath} · 位置 {conversionDraft.from}〜{conversionDraft.to}</p>
                <p className="mt-1 text-xs text-stone-500">{tokenSummary(conversionDraft.result)} · 終了: {conversionDraft.result.provider_response.finish_reason ?? "不明"} · {conversionDraft.candidateText === conversionDraft.result.candidate_text ? "Provider候補のまま" : "候補を編集済み"}</p>
              </div>
              <Button
                type="button"
                disabled={conversionValidationBusy || !conversionDraft.validation.valid || !conversionDraft.candidateText.trim()}
                title={!conversionDraft.validation.valid ? "常用漢字外の文字を直してから反映してください" : undefined}
                onClick={() => void applyRomajiConversionCandidate()}
              >
                {conversionValidationBusy ? <LoaderCircle className="animate-spin" size={14} /> : <Languages size={14} />}
                選択範囲へ反映
              </Button>
            </div>

            <div className="mt-4 grid gap-4 lg:grid-cols-2">
              <section className="min-w-0 rounded-xl border border-stone-200 bg-stone-50 p-4">
                <h3 className="text-sm font-semibold">元のRomaji</h3>
                <p className="mt-1 text-xs text-stone-500">変換開始時の選択本文 · 読取り専用</p>
                <pre className="mt-3 max-h-[460px] overflow-auto whitespace-pre-wrap break-words rounded-lg bg-white p-3 font-mono text-sm leading-7 text-stone-700">{conversionDraft.sourceText}</pre>
              </section>
              <section className="min-w-0 rounded-xl border border-stone-200 bg-white p-4">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div><h3 className="text-sm font-semibold">日本語候補</h3><p className="mt-1 text-xs text-stone-500">自由に編集できます。保存はしません。</p></div>
                  {conversionValidationBusy ? (
                    <Badge className="bg-stone-100 text-stone-600"><LoaderCircle className="animate-spin" size={12} />検査中</Badge>
                  ) : conversionDraft.validation.valid ? (
                    <Badge className="bg-[#e5f1ea] text-moss">常用漢字検査 OK</Badge>
                  ) : (
                    <Badge className="bg-rose-100 text-rose-800">反映停止</Badge>
                  )}
                </div>
                <textarea
                  value={conversionDraft.candidateText}
                  maxLength={5_000_000}
                  onChange={(event) => {
                    setConversionValidationBusy(true);
                    setConversionDraft((current) => current ? {
                      ...current,
                      candidateText: event.target.value,
                      validation: { valid: false, unsupported_kanji: [] },
                    } : current);
                  }}
                  spellCheck={false}
                  className="mt-3 min-h-[330px] w-full resize-y rounded-lg border border-stone-200 bg-[#fffdf9] p-3 text-sm leading-7 outline-none focus:border-moss"
                />
                {!conversionDraft.validation.valid && (
                  <div className="mt-3 rounded-lg border border-rose-200 bg-rose-50 px-3 py-2 text-xs leading-5 text-rose-950">
                    <p className="font-semibold">常用漢字外: {conversionDraft.validation.unsupported_kanji.join("、")}</p>
                    <p>読みを推測して自動置換はしません。候補を編集すると再検査します。</p>
                  </div>
                )}
                <p className="mt-3 text-xs leading-5 text-stone-500">反映時にもCoreで再検査します。本文が変換開始時から変わっていた場合は、候補が正しくても反映を止めます。</p>
              </section>
            </div>
          </div>
        )}
      </div>

      <div className={activeWorkspaceView === "held_text" ? "" : "hidden"} role="tabpanel">
        {!heldText ? (
          <div className="grid min-h-[420px] place-items-center px-6 py-12 text-center">
            <div><Clipboard className="mx-auto text-stone-300" size={34} /><h3 className="mt-3 text-sm font-semibold">保持文章はありません</h3><p className="mt-2 max-w-md text-xs leading-5 text-stone-500">Assistant応答の「保持文章にする」から一件だけ一時保持できます。アプリ終了時とProject切替時に消去します。</p></div>
          </div>
        ) : (
          <div className="p-4">
            <div className="flex flex-wrap items-start justify-between gap-3 rounded-xl border border-[#cddfd2] bg-[#f6faf7] p-4">
              <div className="min-w-0">
                <div className="flex flex-wrap items-center gap-2"><Badge className="bg-white text-moss">Turn {heldText.sourceTurn}</Badge><span className="text-xs font-semibold text-moss">{heldText.provider} / {heldText.modelId}</span></div>
                <p className="mt-2 truncate text-sm font-medium" title={heldText.sourceThreadTitle}>{heldText.sourceThreadTitle}</p>
                <p className="mt-1 text-xs text-stone-500">{heldText.content.length.toLocaleString()}文字 · {(new TextEncoder().encode(heldText.content).length / 1_000).toFixed(1)} KB · {heldText.content === heldText.originalContent ? "元の応答と同じ" : "編集済み"} · メモリ内だけ</p>
              </div>
              <div className="flex flex-wrap items-center justify-end gap-2">
                <Button
                  type="button"
                  variant="secondary"
                  size="sm"
                  disabled={!heldText.content.trim()}
                  title={!heldText.content.trim() ? "保持文章が空です" : undefined}
                  onClick={onQuoteHeldTextToUserInput}
                >
                  <Quote size={14} />User Inputへ引用追加
                </Button>
                <Button
                  type="button"
                  size="sm"
                  disabled={!file || editorSelectionCount !== 1}
                  title={!file ? "本文Editorでファイルを開いてください" : editorSelectionCount !== 1 ? "複数選択を一つにしてください" : undefined}
                  onClick={applyHeldTextToDocument}
                >
                  <Clipboard size={14} />{editorHasSelection ? "選択範囲を置換" : "カーソル位置へ挿入"}
                </Button>
                {confirmClearHeldText ? (
                  <div className="flex flex-wrap items-center gap-2 rounded-lg border border-rose-200 bg-rose-50 px-3 py-2 text-xs text-rose-950">
                    <span>この保持文章を消去しますか？</span>
                    <Button type="button" variant="quiet" size="sm" onClick={() => setConfirmClearHeldText(false)}>やめる</Button>
                    <Button type="button" variant="outline" size="sm" className="text-rose-700" onClick={() => { onClearHeldText(); setConfirmClearHeldText(false); }}>本当に消去</Button>
                  </div>
                ) : (
                  <Button type="button" variant="quiet" size="sm" className="text-rose-700" onClick={() => setConfirmClearHeldText(true)}><Trash2 size={14} />保持文章を消去</Button>
                )}
              </div>
            </div>
            <div className="mt-4 flex flex-wrap items-center gap-2">
              <Button type="button" variant="outline" size="sm" disabled={!heldCanUndo} onClick={undoHeldText}><Undo2 size={14} />元に戻す</Button>
              <Button type="button" variant="outline" size="sm" disabled={!heldCanRedo} onClick={redoHeldText}><Redo2 size={14} />やり直す</Button>
              <span className="text-xs text-stone-500">⌘Z／⇧⌘Zでも操作できます。</span>
            </div>
            <div ref={heldEditorHost} className="mt-3 overflow-hidden rounded-xl border border-stone-200" />
            <p className="mt-3 text-xs leading-5 text-stone-500">本文への反映は一回のUndoで戻せる未保存変更です。位置・範囲は本文またはCommand Paletteで決めます。保持文章は消えず、自動保存・Context更新・AI送信も行いません。</p>
          </div>
        )}
      </div>
    </Card>
  );
}

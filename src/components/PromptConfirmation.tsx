import {
  CheckCircle2,
  FileText,
  FolderCog,
  Info,
  LoaderCircle,
  LockKeyhole,
  RefreshCw,
  Save,
  ShieldCheck,
  Sparkles,
} from "lucide-react";

import { Badge } from "./ui/badge";
import { Button } from "./ui/button";
import { Card } from "./ui/card";
import type { MarkdownStatus, PromptCandidate, RomajiAssistMode } from "../types";

function selectedProviderLabel(providerId: string) {
  if (providerId === "openai") return "OpenAI（REMOTE）";
  if (providerId === "xai") return "xAI（REMOTE）";
  if (providerId === "alibaba_model_studio") return "Alibaba Cloud Model Studio（REMOTE）";
  if (providerId === "google_gemini") return "Google Gemini（REMOTE）";
  if (providerId === "anthropic_claude") return "Anthropic Claude（REMOTE）";
  return "LM Studio（LOCAL）";
}

export function statusLabel(status: MarkdownStatus) {
  return {
    canonical: "正典",
    noncanonical: "非正典",
    unreviewed: "未審査",
    rejected: "没",
    unclassified: "未分類",
  }[status];
}

interface PromptConfirmationProps {
  systemPrompt: string;
  userInput: string;
  romajiAssistMode: RomajiAssistMode;
  canonicalDeclaration: boolean;
  candidate: PromptCandidate | null;
  approved: boolean;
  providerReady: boolean;
  selectedProvider: string;
  selectedModelId: string;
  activeThreadTitle: string | null;
  needsReview: boolean;
  savingSystemPrompt: boolean;
  buildingCandidate: boolean;
  sending: boolean;
  onSystemPromptChange: (value: string) => void;
  onUserInputChange: (value: string) => void;
  onRomajiAssistModeChange: (value: RomajiAssistMode) => void;
  onCanonicalDeclarationChange: (value: boolean) => void;
  onSaveSystemPrompt: () => void;
  onReloadProjectSettings: () => void;
  onOpenDataDirectory: () => void;
  onBuildCandidate: () => void;
  onApprove: () => void;
  onSend: () => void;
}

export function PromptConfirmation({
  systemPrompt,
  userInput,
  romajiAssistMode,
  canonicalDeclaration,
  candidate,
  approved,
  providerReady,
  selectedProvider,
  selectedModelId,
  activeThreadTitle,
  needsReview,
  savingSystemPrompt,
  buildingCandidate,
  sending,
  onSystemPromptChange,
  onUserInputChange,
  onRomajiAssistModeChange,
  onCanonicalDeclarationChange,
  onSaveSystemPrompt,
  onReloadProjectSettings,
  onOpenDataDirectory,
  onBuildCandidate,
  onApprove,
  onSend,
}: PromptConfirmationProps) {
  const providerLabel = candidate?.provider_target.provider ?? selectedProviderLabel(selectedProvider);
  return (
    <section id="prompt-review-panel" className="mt-5 space-y-5" tabIndex={-1}>
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <p className="text-xs font-medium uppercase tracking-[0.16em] text-moss">MVP · 送信と履歴</p>
          <h2 className="mt-1 text-xl font-semibold tracking-tight">送信内容を、ここで最後に確認する</h2>
          <p className="mt-1 text-sm text-stone-600">組み立てと承認はローカルです。承認後にだけ、表示したProviderへ送ります。</p>
        </div>
        <Badge className={providerReady ? "bg-[#e5f1ea] text-moss" : "bg-amber-100 text-amber-900"}>{providerReady ? "送信準備OK" : selectedProvider === "lm_studio" ? "LOCAL Model未準備" : "APIキー未設定"}</Badge>
      </div>

      <div className="grid gap-5 xl:grid-cols-[minmax(0,0.9fr)_minmax(0,1.1fr)]">
        <Card className="overflow-hidden">
          <div className="border-b border-stone-100 px-5 py-4">
            <div className="flex items-center justify-between gap-3">
              <div className="flex items-center gap-2"><LockKeyhole className="text-moss" size={17} /><h3 className="text-sm font-semibold">System Prompt</h3></div>
              <Badge>{systemPrompt.trim() ? "設定あり" : "空"}</Badge>
            </div>
            <p className="mt-1 text-xs leading-5 text-stone-500">Projectごとの設定です。内容は確認画面で常に見え、見えない固定指示は追加しません。</p>
          </div>
          <div className="p-4">
            <textarea
              id="system-prompt-input"
              value={systemPrompt}
              onChange={(event) => onSystemPromptChange(event.target.value)}
              className="min-h-40 w-full resize-y rounded-xl border border-stone-200 bg-[#fcfbf8] px-3 py-3 text-sm leading-6 outline-none placeholder:text-stone-400 focus:border-moss focus:ring-2 focus:ring-moss/15"
              placeholder="初期値は空です。必要なときだけ、ここへ設定を書きます。"
            />
            <div className="mt-3 flex flex-wrap items-center justify-between gap-3">
              <p className="text-xs text-stone-500">保存先: Project設定の system-prompt.md</p>
              <div className="flex flex-wrap gap-2">
                <Button variant="quiet" size="sm" onClick={onReloadProjectSettings}><RefreshCw size={14} />再読み込み</Button>
                <Button variant="quiet" size="sm" onClick={onOpenDataDirectory}><FolderCog size={14} />データフォルダを開く</Button>
                <Button variant="secondary" size="sm" onClick={onSaveSystemPrompt} disabled={savingSystemPrompt}>
                  {savingSystemPrompt ? <LoaderCircle className="animate-spin" size={14} /> : <Save size={14} />}
                  保存する
                </Button>
              </div>
            </div>
          </div>
        </Card>

        <Card className="overflow-hidden">
          <div className="border-b border-stone-100 px-5 py-4">
            <div className="flex items-center gap-2"><Sparkles className="text-moss" size={17} /><h3 className="text-sm font-semibold">User Input</h3></div>
            <p className="mt-1 text-xs leading-5 text-stone-500">自然な言葉のまま入力します。AIによる前処理や書き換えは行いません。</p>
          </div>
          <div className="p-4">
            <textarea
              id="user-input-field"
              value={userInput}
              onChange={(event) => onUserInputChange(event.target.value)}
              className="min-h-40 w-full resize-y rounded-xl border border-stone-200 bg-[#fcfbf8] px-3 py-3 text-sm leading-6 outline-none placeholder:text-stone-400 focus:border-moss focus:ring-2 focus:ring-moss/15"
              placeholder="AIに伝えたいことを、自由に書いてください。"
            />
            <label className="mt-3 grid gap-1 text-xs font-medium text-stone-600">
              Romaji会話補助
              <select
                value={romajiAssistMode}
                onChange={(event) => onRomajiAssistModeChange(event.target.value as RomajiAssistMode)}
                className="rounded-xl border border-stone-200 bg-white px-3 py-2 text-sm outline-none focus:border-moss"
              >
                <option value="auto">自動（推奨）</option>
                <option value="force_on">今回使う</option>
                <option value="off">使用しない</option>
              </select>
              <span className="font-normal leading-5 text-stone-500">元のUser Inputは書き換えません。自動では高い確度でRomajiと判断できた場合だけ、一時System instructionを送信候補へ追加します。</span>
            </label>
            <label className="mt-3 flex cursor-pointer items-start gap-3 rounded-xl border border-[#d8e6dc] bg-[#f2f8f4] px-3 py-3 text-sm">
              <input
                type="checkbox"
                className="mt-0.5 h-4 w-4 accent-[#416255]"
                checked={canonicalDeclaration}
                onChange={(event) => onCanonicalDeclarationChange(event.target.checked)}
              />
              <span><span className="font-medium text-moss">この入力を正典として宣言する</span><span className="mt-0.5 block text-xs leading-5 text-stone-600">この送信候補では最上位の創作上の情報として表示します。送信成功時にProjectの正典宣言メモへ残します。</span></span>
            </label>
          </div>
        </Card>
      </div>

      <Card className="overflow-hidden">
        <div className="flex flex-wrap items-center justify-between gap-4 border-b border-stone-100 px-5 py-4">
          <div>
            <div className="flex items-center gap-2"><ShieldCheck className="text-moss" size={17} /><h3 className="text-sm font-semibold">送信先とThread</h3></div>
            <p className="mt-1 text-xs text-stone-500">{providerLabel} / {candidate?.provider_target.model_name ?? (selectedModelId || "Model未選択")}へ、{activeThreadTitle ? `「${activeThreadTitle}」の続きとして` : "新しいThreadとして"}送ります。</p>
          </div>
          <div className="flex flex-wrap gap-2"><Badge>{providerLabel}</Badge><Badge>{candidate?.provider_target.model_name ?? (selectedModelId || "Model未選択")}</Badge></div>
        </div>
        <div className="flex flex-wrap items-center justify-between gap-4 p-4">
          <div className="flex items-start gap-2 text-xs leading-5 text-stone-500"><Info className="mt-0.5 shrink-0 text-moss" size={15} /><p>「組み立てる」はローカル処理です。資料と過去の成功ターンはCoreが再読込みし、確認画面へ渡します。</p></div>
          <Button onClick={onBuildCandidate} disabled={buildingCandidate}>
            {buildingCandidate ? <LoaderCircle className="animate-spin" size={16} /> : <FileText size={16} />}
            送信候補を組み立てる
          </Button>
        </div>
      </Card>

      {needsReview && !candidate && (
        <div className="rounded-2xl border border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-950">内容が変わったため、以前の承認は無効になりました。もう一度、送信候補を組み立てて確認してください。</div>
      )}

      {candidate && (
        <Card className="overflow-hidden">
          <div className="border-b border-stone-100 bg-[#f8faf8] px-5 py-4">
            <div className="flex flex-wrap items-center justify-between gap-3"><div><div className="flex items-center gap-2"><CheckCircle2 className="text-moss" size={18} /><h3 className="text-base font-semibold">送信候補の確認</h3></div><p className="mt-1 text-xs text-stone-500">この表示にない内容は、送信候補へ追加していません。</p></div><Badge className={approved ? "bg-[#e5f1ea] text-moss" : ""}>{approved ? "承認済み" : "未承認"}</Badge></div>
          </div>
          <div className="space-y-5 p-5">
            <section className={`rounded-2xl border p-4 ${candidate.romaji_assist.applied ? "border-[#b9d5c1] bg-[#eff8f1]" : "border-stone-200 bg-stone-50"}`}>
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div>
                  <h4 className="text-sm font-semibold">Romaji会話補助</h4>
                  <p className="mt-1 text-xs leading-5 text-stone-500">モード: {candidate.romaji_assist.mode === "auto" ? "自動" : candidate.romaji_assist.mode === "force_on" ? "今回使う" : "使用しない"} · 自動判定: {candidate.romaji_assist.detected ? "Romaji候補" : "対象外"}</p>
                </div>
                <Badge className={candidate.romaji_assist.applied ? "bg-[#d8eadc] text-moss" : ""}>{candidate.romaji_assist.applied ? "ON" : "OFF"}</Badge>
              </div>
              {candidate.romaji_assist.instruction ? (
                <details className="mt-3 rounded-xl border border-[#cddfd2] bg-white px-4 py-3">
                  <summary className="cursor-pointer text-sm font-medium">追加する一時System instruction全文</summary>
                  <pre className="mt-3 max-h-72 overflow-auto whitespace-pre-wrap break-words border-t border-stone-100 pt-3 font-mono text-xs leading-5 text-stone-700">{candidate.romaji_assist.instruction}</pre>
                </details>
              ) : (
                <p className="mt-3 text-xs leading-5 text-stone-500">一時System instructionは追加しません。</p>
              )}
            </section>
            <section>
              <h4 className="text-sm font-semibold">選択したContext（{candidate.contexts.length}件）</h4>
              <div className="mt-3 space-y-3">
                {candidate.contexts.length === 0 ? <p className="rounded-xl bg-stone-50 px-3 py-3 text-sm text-stone-500">Contextは選ばれていません。User Inputだけを送信候補にします。</p> : candidate.contexts.map((context, index) => (
                  <details key={`${index}-${context.source_kind}-${context.source_id}`} className="rounded-xl border border-stone-200 bg-[#fcfbf8] px-4 py-3">
                    <summary className="cursor-pointer list-none"><div className="flex flex-wrap items-center gap-2"><Badge className="bg-[#e5f1ea] text-moss">{index + 1}</Badge><span className="text-sm font-medium">{context.file_name}</span><Badge>{statusLabel(context.status)}</Badge><Badge>{context.role === "negative" ? "ネガティブ" : "参照"}</Badge>{context.source_kind === "canonical_memo" && <Badge className="bg-[#e5f1ea] text-moss">宣言メモ</Badge>}</div><p className="mt-1 truncate text-xs text-stone-500">{context.relative_path}</p></summary>
                    <pre className="mt-3 max-h-64 overflow-auto whitespace-pre-wrap break-words border-t border-stone-100 pt-3 font-mono text-xs leading-5 text-stone-700">{context.content}</pre>
                  </details>
                ))}
              </div>
            </section>

            <section>
              <h4 className="text-sm font-semibold">送信する会話履歴（{candidate.conversation_history.length}ターン）</h4>
              <p className="mt-1 text-xs leading-5 text-stone-500">既存Threadで「次回参照する」とした成功済みターンだけを古い順に送ります。OpenAI側の隠れた会話状態は使いません。</p>
              <div className="mt-3 space-y-3">
                {candidate.conversation_history.length === 0 ? <p className="rounded-xl bg-stone-50 px-3 py-3 text-sm text-stone-500">{activeThreadTitle ? "このThreadで次回参照する過去ターンはありません。現在のContextとUser Inputだけを送ります。" : "過去の会話はありません。新しいThreadの最初の送信です。"}</p> : candidate.conversation_history.map((turn) => (
                  <details key={turn.message_id} className="rounded-xl border border-stone-200 bg-[#fcfbf8] px-4 py-3">
                    <summary className="cursor-pointer text-sm font-medium">Turn {turn.turn} のUser / Assistant全文</summary>
                    <p className="mt-3 text-xs font-semibold text-moss">User</p><pre className="mt-1 max-h-48 overflow-auto whitespace-pre-wrap break-words rounded-xl bg-stone-100 p-3 font-mono text-xs leading-5">{turn.user_prompt}</pre>
                    <p className="mt-3 text-xs font-semibold text-moss">Assistant</p><pre className="mt-1 max-h-48 overflow-auto whitespace-pre-wrap break-words rounded-xl bg-stone-100 p-3 font-mono text-xs leading-5">{turn.assistant_response}</pre>
                  </details>
                ))}
              </div>
            </section>

            <section className="grid gap-4 lg:grid-cols-2">
              <div className="rounded-2xl border border-stone-200 p-4"><h4 className="text-sm font-semibold">User Input Diff</h4><p className="mt-2 text-sm text-moss">差分なし</p><p className="mt-1 text-xs leading-5 text-stone-500">Romaji会話補助がONでも元の入力は書き換えません。追加する指示は上の専用欄と最終Prompt全文で確認できます。</p><pre className="mt-3 max-h-40 overflow-auto whitespace-pre-wrap break-words rounded-xl bg-stone-50 p-3 font-mono text-xs leading-5 text-stone-700">{candidate.user_input_diff.sent || "（空の入力）"}</pre></div>
              <div className="rounded-2xl border border-stone-200 p-4"><h4 className="text-sm font-semibold">Provider / Model</h4><dl className="mt-3 space-y-2 text-sm"><div className="flex justify-between gap-4"><dt className="text-stone-500">Provider</dt><dd className="font-medium">{candidate.provider_target.provider}</dd></div><div className="flex justify-between gap-4"><dt className="text-stone-500">Model</dt><dd className="font-medium">{candidate.provider_target.model_name}</dd></div><div className="flex justify-between gap-4"><dt className="text-stone-500">識別子</dt><dd className="font-mono text-xs">{candidate.provider_target.model_id}</dd></div><div className="flex justify-between gap-4"><dt className="text-stone-500">送信先</dt><dd className="font-mono text-xs">{candidate.provider_target.endpoint_label}</dd></div><div className="flex justify-between gap-4"><dt className="text-stone-500">Reasoning</dt><dd>{candidate.provider_target.reasoning_label}</dd></div><div className="flex justify-between gap-4"><dt className="text-stone-500">最大出力</dt><dd>{candidate.provider_target.max_output_tokens} Token</dd></div></dl></div>
            </section>

            <section><h4 className="text-sm font-semibold">最終Prompt全文</h4><pre className="mt-3 max-h-[460px] overflow-auto whitespace-pre-wrap break-words rounded-2xl border border-stone-200 bg-[#262522] p-4 font-mono text-xs leading-5 text-stone-100">{candidate.preview_text}</pre></section>

            <div className={`flex flex-wrap items-center justify-between gap-4 rounded-2xl border p-4 ${approved ? "border-[#b9d5c1] bg-[#eff8f1]" : "border-stone-200 bg-stone-50"}`}>
              <div><p className="text-sm font-semibold">{approved ? "この送信候補をCoreで固定・承認しました" : "確認できたら、明示的に承認します"}</p><p className="mt-1 text-xs leading-5 text-stone-600">{approved ? "送信を開始すると、この承認は一度だけ消費されます。通信結果が不明な場合も自動再送せず、再確認・再承認が必要です。" : "System Prompt、Context、Thread、入力、正典宣言、Provider、Modelのどれかを変えると、承認は無効になります。"}</p></div>
              {!approved ? <Button onClick={onApprove}><CheckCircle2 size={16} />この内容を承認する</Button> : <Button onClick={onSend} disabled={!providerReady || sending}>{sending ? <LoaderCircle className="animate-spin" size={16} /> : <Sparkles size={16} />}{sending ? `${candidate.provider_target.model_name}が応答中` : "承認済み内容を送信する"}</Button>}
            </div>
          </div>
        </Card>
      )}
    </section>
  );
}

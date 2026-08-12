# f-Workbench Architecture

> 状態: MVPの基本軸、初期技術選定、送信・履歴の最小構造を定める設計書。Promptの定型説明の細部や将来用の設定項目は必要になるまで固定しない。
>
> この文書は [DevelopmentCharter.txt](DevelopmentCharter.txt) と [Non_Goals.txt](Non_Goals.txt) に従う。用語は [Glossary.md](Glossary.md) を正とし、採否が確定した判断は [DECISIONS.md](DECISIONS.md) に記録する。MVP後のProvider・Routing・費用・プライバシー構想は [MULTI_PROVIDER_VISION.md](MULTI_PROVIDER_VISION.md) に分離する。

## 1. 目的とMVPの境界

f-Workbenchは、人間がMarkdown／プレーンテキスト資産とAIを自分で選択・確認・制御して使うためのWorkbenchである。AIは判断や創作を代行せず、人間の思考・創作・開発を支援する交換可能な部品として扱う。

MVPの目的は、多機能なAIクライアントを作ることではない。次の一本道が、実UIを通して正しく動くことを確認することである。

1. 任意のローカルフォルダを単一Projectとして選ぶ。
2. 対応するテキスト資料を一覧化し、ユーザーが送る資料・順番・用途を選ぶ。
3. 送信内容をすべて確認して、ユーザーが承認する。
4. 外部AIから応答を得る。
5. 送信内容と応答をThreadへSnapshotとして保存し、後で読み返す。

MVPの初期対応OSはmacOSとする。Windows対応は将来の対象だが、現在のMVP範囲には含めない。

### MVPで実装しないこと

- 複数Projectの同時管理・同時表示（選択中Projectは一つだけとし、別フォルダへの明示切替は行える）
- AIによるContext自動選択、査読、正典化、RAG
- ローカルAIによる前処理
- 自律エージェント、共同作業、ログイン、同期
- Provider以外の外部通信
- 高度なUI装飾、音声入力、Providerへの画像入力、Provider比較

これらを将来追加できる余地は残すが、MVPの実装条件にはしない。

## 2. 構成と責務

```mermaid
flowchart LR
    UI["UI"] --> CMD["Command"]
    CMD --> CORE["Core"]
    CORE --> PIPE["Pipeline"]
    PIPE --> CTX["Context"]
    CTX --> PROMPT["Prompt"]
    PIPE --> PROMPT
    PROMPT --> REVIEW["送信内容の確認・承認"]
    REVIEW --> PROVIDER["Provider"]
    PROVIDER --> MODEL["Model"]
    MODEL --> STORE["Storage"]
    STORE --> THREAD["Thread / Message Snapshot"]
    CORE --> LEDGER["Projectの正典宣言メモ"]
```

| 要素 | 責務 |
|---|---|
| UI | Project選択、Context選択、順番・用途の指定、Prompt確認、Thread表示などの操作を提供する。UI自身は業務判断を持たない。 |
| Command | GUI、ショートカット、Command Paletteなどの操作をCoreへの要求として表す。 |
| Core | UI・特定Providerから独立し、Command、Pipeline、Thread、Project設定を統括する。 |
| Pipeline | Context収集、Prompt組立、確認、Provider送信、保存の順番を管理する。 |
| Provider | LOCAL／REMOTE AIとの通信を担当する交換可能な部品。最終生成先は人が明示選択する。 |
| Storage | Thread、Message Snapshot、正典宣言メモをSQLiteへローカル保存する。Project設定、System Prompt、Providerのモデルキャッシュは直接確認できる設定ファイルとして別に保存する。 |

UIの操作はすべてCommandとしてCoreへ渡す。将来UIを作り替えても、Core・Command・Pipelineの意味を保つ。

### 2.1 初期技術構成

- デスクトップアプリの土台には **Tauri** を使う。軽さを優先するためである。
- UIは **React + TypeScript + shadcn/ui + Tailwind CSS** を初期構成とする。Tailwind CSSは色・余白・文字サイズなどの見た目を部品ごとに指定しやすくする仕組みであり、デザインテーマを今の段階で固定するものではない。shadcn/uiの部品はアプリ側で管理・調整できる形で扱い、見た目を先に作り込みすぎない。
- macOS Keychainには、Rust側で **`keyring` クレート**を直接使う。APIキーの読書きは引き続きCoreだけが行う。
- SQLiteには、Rust側で **`rusqlite` クレート**を使う。これにより、合意済みの `~/Documents/f-Workbench Data/` にデータベースを置き、CoreだけがSQLを扱う。Tauri Plugin SQLは採用しない。
- Tauri WebViewには本番用CSPを設定し、画面資産、Tauri IPC、ローカル画像のData URL、CodeMirrorに必要なインラインStyleだけを許可する。開発時はこれにViteのlocalhost／WebSocketだけを追加し、任意の外部接続を許可しない。

## 3. Projectとテキスト資料

### 3.1 Projectの範囲

MVPでは、一度に扱うProjectは一つだけである。Projectは任意のローカルフォルダをルートとして持つ。前回開いたProjectはWorkbench側に記憶し、次回起動時に復元する。参照先フォルダが存在しない、または読めないときは、以前の設定を勝手に書き換えず、フォルダの再選択を案内する。将来、別リポジトリをProjectとして参照できるようにする。Project内の文章を書き換えるのは、後述のEditorでユーザーが明示的に作成・編集・保存した場合だけとし、探索、Context選択、Prompt組立、AI応答だけでは書き換えない。

Project設定はWorkbench側のローカル設定として保存する。参照先リポジトリのルートには保存しない。設定はUIから操作し、Commandで設定フォルダを直接開くこともできる。

MVPのWorkbenchデータは、ソースコードのリポジトリや参照対象のリポジトリの中には置かない。macOSでの初期既定位置は、ユーザーが確認しやすい `~/Documents/f-Workbench Data/` とする。UIのCommandからこのフォルダを開けるようにする。隠すための保存場所ではなく、通常の設定・履歴データを分けて保つための場所である。

Workbenchのデータフォルダは、概念上、次の構成を持つ。

```text
f-Workbench Data/
├── workbench-settings.json
├── ProjectSettings/
│   └── <Project名>--<16桁Project ID>/
│       ├── project-settings.json
│       └── system-prompt.md
├── ProviderCache/
│   ├── openai-models.json
│   ├── xai-models.json
│   ├── gemini-models.json
│   └── anthropic-models.json
└── f-workbench.sqlite3
```

`workbench-settings.json` は、前回開いたProjectの参照、モデルキャッシュの有効日数や探索上限など、Workbench全体に属する設定を持つ。`project-settings.json` は機械的なProject設定を持つ。Project名が重複しても混同しないよう、設定フォルダ名には正規化済みルートから作る64-bit・16進16桁のProject IDを付ける。従来の8桁IDは、ルート完全一致を確認した場合だけ設定・Thread・正典宣言メモを新IDへ移行する。正典宣言メモにもProjectルートを保持し、既存Threadから帰属を復元できない旧メモ、旧ID／移行先IDに別ルートが混在する場合、新旧設定フォルダが同時に存在する場合は、自動統合せず停止する。`system-prompt.md` は人間が直接読める本文として別に持ち、初期内容は空とする。

`openai-models.json`、`xai-models.json`、`gemini-models.json`、`anthropic-models.json` は取得日時を含む、再取得できるProvider別のモデル一覧キャッシュである。ユーザーは内容を直接確認でき、ファイル全体を削除して再取得させられる。MVPでは一部だけを消す機能は持たない。

Project設定には少なくとも次を保持する。

- Projectルートフォルダ
- ルートからの相対パスで表す除外フォルダ一覧
- Projectルートからの正規化した相対パスで表す、Markdownごとの任意の分類情報

APIキーなどの秘密情報はProject設定にもリポジトリにも保存しない。

各JSONの厳密な項目名や検証規則は、実装する画面に必要になった最小限から決める。将来のためだけに大きな設定形式を先に固定しない。

MarkdownをProject内で移動・改名して相対パスが変わった場合、MVPでは分類や用途を自動追跡しない。その資料は未分類として扱い、ユーザーが必要に応じて設定し直す。

設定JSONを直接編集した結果として読み込めなくなった場合、Workbenchは元ファイルを上書きしない。UIは穏やかに読み込み失敗を示し、「設定ファイルを開く」と「再読み込み」を提供する。設定の初期化は、将来追加する場合も別の明示操作とする。

設定JSON、System Prompt、Providerモデルキャッシュは、完成した内容を同じフォルダの一時ファイルへ書き、同期後に置き換える。途中失敗で以前の正常ファイルを切り詰めない。Project選択時にはシンボリックリンクのルートを拒否し、選択時の正規パスとファイルシステム上のIdentityをSessionへ固定する。探索、Context読込み、Editor作成・保存・プレビューの前後でIdentityを再確認し、同じパスが別フォルダやリンクへ差し替えられた場合はProjectを選び直すまで停止する。

### 3.2 テキスト資料の発見と読込み

Context候補として扱うテキスト資料は `.md` と `.txt` とする。どちらもProjectルート以下を再帰的に探索するが、除外フォルダ以下は探索しない。`.txt` は文字装飾や構文解釈を行わず、ファイル内容をそのままプレーンテキストとして扱う。分類、Contextの参照／ネガティブ指定、順序指定、確認、Snapshotには `.md` と同じ安全境界を適用する。

隠しフォルダ・隠しファイルは探索も表示もしない。シンボリックリンクは追わず、表示もしない。他リポジトリを参照したい場合は、ユーザーがそのフォルダを明示的にProjectとして選ぶ。

探索と読込みと送信は別の操作である。

探索後に資料が大きくなった場合も、Context候補表示とPrompt組立では設定済みの現在容量上限を超えて全量読込みしない。選択したProjectファイルは現在の実読込み量を合算し、上限を超えた時点で再探索またはContext削減を求める。読込みは上限+1 byteまでに制限し、サイズ情報だけを信用しない。

### 3.3 単一ファイル執筆Editor

最初の執筆Editorは、選択中Project内で既存の探索結果に含まれる `.md`／`.txt` 一件だけを開く。新規作成先もProjectルートまたは探索済みの非除外フォルダに限定する。Project外、隠しファイル・隠しフォルダ、シンボリックリンク、未知の拡張子はCoreで拒否し、UIから渡されたパスをそのまま信用しない。

EditorにはCodeMirror 6を使う。最初に必要な機能は単一ファイルの文章編集、標準のUndo／Redo・コピー・貼り付け・切り取り・全文選択、検索、行番号・現在行／総行数、手動保存、`Command + S`、未保存表示に限定する。複数タブ、分割比較、自動保存、ファイル名変更・移動、新規フォルダ作成、Markdownプレビュー、AIによる自動編集はまだ追加しない。

Editorで開ける一件の上限は5MB固定とし、設定項目は増やさない。新規ファイルはUTF-8・LF改行の空ファイルとし、拡張子の初期値は `.md`、選択肢は `.md`／`.txt` だけとする。ファイル名と拡張子はCoreで別々に検証し、同名ファイルを上書きしない。

保存は自動で行わず、明示的な保存操作だけで開始する。開いた時点の本文から作った不透明なRevisionをCoreが返す。通常保存は同じフォルダの一時ファイルへ全文を書いて同期し、その準備完了後にProjectルート、対象パス、現在のディスク本文とRevisionをもう一度確認して、直後に元ファイルと入れ替える。外部変更があれば上書きを止め、Editorの未保存内容を保持したまま再読込みを選べるようにする。途中失敗時は元ファイルを残す。

通常の外部Editor保存を検知する窓はこの直前再確認で最小化する。ただし、協調しない別プロセスが最後の確認とOSの置換命令のごく短い間に書き込む競合まで、汎用ファイルパスAPIだけで完全排除したとは扱わない。同様に、Projectルート確認直後の同一ユーザーによる瞬間的な差替えを完全排除するには、将来directory handle基準の入出力へ変更する必要がある。現在の保証は、決定的な差替えを拒否し、操作前後の不一致を検出して結果を返さないことである。

未保存のEditor内容はContextやPromptへ自動的に渡さない。作成・保存後はProject Scan上のファイル情報と選択済みContext本文を更新し、以前のPrompt承認を無効にする。Prompt組立時には従来どおりCoreが保存済みファイルを再読込みする。Editorを開く、文章を選択する、AI応答を見るだけではProvider通信を始めない。

AI応答とEditorの橋渡しは、まずコピーだけを独立して追加する。各Assistant Message Snapshotの応答本文には「一ターン全文」と「選択部分」のコピー操作を置く。一ターン全文はその応答本文だけを対象とし、Provider／Model表示、Token、送信Prompt、別ターンを含めない。選択部分は、選択の開始と終了が同じAssistant応答本文内にある場合だけ許可し、別ターンや送信Snapshotをまたぐ選択を拒否する。

コピーは人がボタンを押したときだけOSクリップボードへ書き込み、失敗時はローカル表示で案内する。コピーによってThread、Message Snapshot、Editor、Project、Context、Prompt承認を変更せず、Provider通信も開始しない。保持文章、Editor挿入、自動保存、AI再送信はコピー操作から分離した後続段階とする。

保持文章は、AI応答本文一件をUIメモリ内だけで一時的に受け渡す単一スロットとする。本文に加えて、取得元Thread ID・Thread名・Message ID・Turn番号・Provider・Modelと、編集判定用の元本文を持つ。最大サイズはEditorと同じ5,000,000 bytesとし、Project、SQLite、JSON、Thread Snapshot、ログへ保存しない。アプリ終了時とProject切替時に消去する。

Editor領域には自由タブではなく、固定の「本文」と「保持文章」の表示切替を置く。将来Diffを追加しても最大三表示とし、複数ファイルタブへ拡張しない。保持文章は保存なしで編集でき、Undo／Redoを提供する。元の応答と内容が異なる間は「編集済み」と明示する。編集内容とUndo履歴は保持文章の置換・消去、Project切替、アプリ終了で消え、Projectや元のMessage Snapshotを変更しない。保持済みの状態で別のAI応答を選んだ場合はインライン二段階確認後だけ置き換え、消去もインライン二段階確認を必須とする。

保持文章から本文への反映は、開いている単一Editorの現在選択へ適用するボタン一個に限定する。選択範囲が空ならカーソル位置へ挿入し、選択範囲があればその範囲を置換する。冒頭・末尾・行範囲は既存Command Paletteでカーソルまたは選択を移動してから同じボタンを使い、新しい位置指定ボタンや予約Commandを増やさない。反映は一回のUndoで戻せる一つの未保存変更とし、実行後は本文表示へ移動する。保持文章は消去せず、自動保存、Context更新、Prompt承認変更、Provider通信を開始しない。Editor未選択、複数選択、反映後に5,000,000 bytesを超える場合は本文を変更せず拒否する。

保持文章をAIとの会話で使う最初の方法は、専用Context種別を増やさず、ユーザーが押す「User Inputへ引用追加」とする。既存User Inputを削らず末尾へ空行を補って、取得元Thread名・Turn・編集済み状態を示す可視の見出しと、各行へMarkdown引用記号 `> ` を付けた本文を追加する。これは権限境界ではなく、AIと人が参照文を読み分けるための表示上の規約である。追加内容は通常のUser Inputとして自由に編集でき、最終Prompt、User Input Diff、Provider／Model確認、明示承認、Message Snapshotの既存経路を通す。追加時は正典宣言をオフへ戻し、古い送信候補と承認を無効にする。保持文章は消去せず、自動Prompt組立・自動送信を行わない。追加後のUser Inputが5,000,000 bytesを超える場合は変更せず拒否する。

ファイル削除は作成・編集・保存の動作確認後に別段階で追加する。初期方式はmacOSのゴミ箱へ移動とし、完全削除は実装しない。

1. 探索では、ファイル名とパスを一覧化する。
2. 本文は、ユーザーがContextとして選んだファイルだけを読む。
3. 外部AIへ送るのは、確認画面で承認されたSnapshotだけである。

最初のMVPでは、複雑な除外パターン言語は採用しない。ユーザーが明示的に選んだフォルダを除外リストへ追加する方式とする。

探索対象の見える候補（`.md`、`.txt`、プレビュー対象画像）の上限は、初期値で **100件** かつ **200MB** とする。容量は対象ファイルの合計サイズとして数え、`1 MB = 1,000,000 bytes` とする。どちらか一方を超えた時点で探索を止め、落ち着いた文面のポップアップで、設定を開く・除外フォルダを選ぶ・中止する、を選べるようにする。

上限は `workbench-settings.json` と設定画面で変更できる。数値を直接入力し、件数は1件単位、容量はMB単位で固定する。スライダーや単位切替は設けない。設定を変更した後は、途中状態を複雑に保持せず、Projectルートから探索し直す。

画像は、正典資料として存在しうるため、ローカルの一覧とプレビュー対象から除外しない。MVPでローカル表示・プレビューする画像は `.png` と `.jpg` とする。プレビューは元画像の縦横を基本20%に縮小し、長辺が3,840px以上の4K級画像では縦横5%に縮小する。縦横比は維持する。探索後に画像が差し替えられても、現在のProject容量上限を超えて全量読込みしない。Decodeは縦横各16,384px、同時割当て256MiBを上限とし、過大画像は元ファイルを変更せず表示を止める。

拡張子と扱いを対応付ける構造は後から増やせるようにするが、将来の対応拡張子は今は決めない。ただしMVPではProviderへ画像を送らず、画像入力は将来の機能とする。

### 3.4 資料の状態

テキスト資料の状態はWorkbenchのProject設定で管理する。`.md`／`.txt` 本文へメタデータ記入を強制しない。

| 状態 | 意味 |
|---|---|
| 未分類 | Workbench上で状態をまだ登録していない。自動選択しない。 |
| 正典 | 通常の創作における正しい設定。 |
| 非正典 | 派生元・別案など。正典を自動的に上書きしない。 |
| 未審査 | 正典候補として管理するが、まだ正典ではない。 |
| 没 | 通常は採用しない設定。遊び・比較・ネガティブ指定に明示的に利用できる。 |

未分類と未審査は別である。未分類は未登録、未審査はユーザーが候補として明示的に登録した状態を表す。

状態は送信の可否を自動的に決めない。送る資料は常にユーザーが選ぶ。

## 4. ContextとPrompt

### 4.1 System Prompt

System PromptはProjectごとの `system-prompt.md` に保存する。UIのCommandから設定画面へ移動して編集でき、設定ファイルを直接開いて編集することもできる。初期内容は空とする。

MVPでは、ユーザーに見えない固定System Promptを外部AIへ送らない。アプリの送信確認・権限・通信制限はCore側で守るローカルのルールであり、外部AIへ送るSystem Promptとは分ける。

### 4.2 Context選択

一回の送信に使うContextは、ユーザーが明示的に選ぶ。選択した各テキスト資料には、順番と用途を持たせる。

| 用途 | 意味 |
|---|---|
| 参照 | 設定・世界観・人物像として扱う資料。 |
| ネガティブ | 出力で避けたい設定・展開・表現を示す資料。没設定をこの用途で使える。 |

Contextの順番はユーザーが指定し、Prompt組立時に勝手に並べ替えない。最終Promptでは各資料の用途と資料状態が確認できる。

### 4.3 正典宣言されたUser Input

通常のUser Inputは非正典の入力として扱う。MVPでは、初期値オフの明示的なUI操作で、ユーザーが「この入力を正典として宣言する」を選べる。

- 宣言の対象はMVPではUser Input全体とする。
- この宣言は、その送信の創作上の優先度を最上位にする。
- アプリの安全・送信確認・通信制限などのルールは、正典宣言で上書きできない。
- 文字列やAIの判定だけで正典宣言を作らない。
- 第2段階では正典宣言の有無を送信候補の確認画面に表示する。正典宣言メモへの保存は、送信成功時にSnapshotとともに行う。

### 4.4 Prompt確認

外部AIへ送る前に、UIは少なくとも次を表示する。

- 選択したMarkdownのファイル名、パス、本文、状態、用途、順番
- 元のUser Inputと送信直前のUser Inputの差分
- 最終Promptの全文
- ProviderとModel
- 継続するThreadで送信対象になる過去のUser／Assistant全文

MVPではUser InputをAIで変換しないため、通常は差分なしである。将来の変換機能を追加しても、何を削除・追加・変更したかを確認できるようにする。

User Inputの本文は自然言語のままとする。一方、組立後のPromptには、送信内容を人が読み分けられる固定の外枠を付ける。概念上の順番は次とする。

1. ProjectのSystem Prompt（空の場合は送らない）
2. 継続するThreadの成功済み会話（古いUser／Assistantターンから順に並べる）
3. ユーザー指定順の現在のContext（用途と状態を明示。`.txt` も本文をそのまま含める）
4. 現在のUser Input（通常入力または正典宣言）

外枠は次の情報を明示する。以下は送信内容を読み分けるための構造例であり、見出しの細かな文言まで固定するものではない。

```text
[System Prompt]                 # 空ならこの節を作らない
<ユーザーが設定した文章>

[Context 1]
Status: <正典 / 非正典 / 未審査 / 没 / 未分類>
Role: <reference / negative>
File: <表示名とProject内の相対パス>
<Markdown本文>

[User Input]
Canonical declaration: <yes / no>
<自然言語のユーザー入力>
```

選択されたContextは、この並びを保って連番で出力する。`Role: negative` は避ける対象を示す役割情報であり、Workbenchはこの役割以外の固定説明や指示文を勝手に付け加えない。固定の外枠と、ユーザーが許可し送信確認へ全文表示する明示的な補助以外に、Workbenchが見えないSystem PromptやAI前処理を追加することはない。

Romaji会話補助はUser Inputを日本語へ書き換える機能ではなく、ローマ字で書かれた日本語の内容へ日本語で返答するための一時System instructionである。設定は「自動」「今回使う」「使用しない」の三択とし、初期値は自動とする。自動では、ASCII英字・空白・基本句読点だけから成り、十分な文字数があり、英字列をローマ字音節として高い確度で分解できる場合だけCoreが発動する。普通の英文、日本語を含む入力、意味不明な英字列、短く曖昧な入力では発動しない。「今回使う」は空でない入力へ明示適用し、「使用しない」は判定結果にかかわらず適用しない。

発動時は、Projectに保存されたSystem Promptを変更せず、その後ろへ可視のWorkbench補助節を付けた実効System Promptを送信候補としてCore内に固定する。補助節は、スペース・コンマ・ピリオドを解釈の手掛かりとすること、表記揺れと助詞の連結を許容すること、固有名詞は原則カタカナ、漢字は常用漢字のみ、迷う語はかな書きとすること、内容へ日本語で応答すること、理解不能時は日本語入力を促すことを指示する。ユーザーが明示しない「そのまま日本語へ翻訳せよ」は含めない。元のUser Input、Context、会話履歴は変更しない。

送信確認では、選択モード、自動判定結果、実際のON／OFF、追加した補助節の全文、補助を含む最終Prompt全文を表示する。モード、User Input、Project System Prompt、Context、Thread、Provider、Modelが変われば以前の承認を無効にする。送信成功時は実効System Promptを通常のMessage Snapshotへ保存し、どの指示で応答を得たか再現できるようにする。検出処理と候補組立はローカルで完結し、候補の組立やモード変更だけではProvider通信を開始しない。

ローマ字→日本語変換はRomaji会話補助とは別機能とする。会話補助はUser Inputを変えず応答の仕方を補助するが、変換はEditorでユーザーが明示選択した一範囲だけを、日本語候補へ置換する執筆操作である。選択だけでは通信せず、「変換候補を作る」を押した場合だけ専用Providerへ送る。空選択、複数選択、5,000文字超過は開始前に拒否する。

変換Provider／Modelは通常会話のProvider／Modelと分離する。初期値はLM Studioで現在読み込まれているLOCAL Modelとし、Qwen 3.5 9Bがあれば優先する。LOCALが利用できない場合もREMOTEへ自動昇格しない。REMOTEはユーザーが明示選択した場合だけ利用でき、送信前に料金が発生する場合があることと、確定料金は各Providerのダッシュボードで確認することを穏やかに表示する。

変換通信へ渡すものは、固定の変換専用System Promptと選択したローマ字本文だけとする。Project System Prompt、Context、Thread履歴、選択外の前後本文は渡さない。専用指示は、入力を英語ではなく日本語のラテン文字表記として扱い、内容への返答・要約・校正・創作や、音の似た別語への言い換えをせず変換だけを行うことを要求する。加えて、表記揺れ、`nn`・`tyo`・`sya`・`tu`、助詞連結、スペースなしの文境界を解釈するための短い固定例を持つ。固有名詞は原則カタカナ、漢字は常用漢字だけ、迷う語はかな書き、スペースは区切りの手掛かりとして基本的に除去、半角コンマは読点、半角ピリオドは句点、改行は維持し、説明・Markdown・引用符を加えず変換本文だけを返す。

変換候補は固定の「Diff」表示へメモリ内だけ保持する。Diffは元のローマ字、編集可能な日本語候補、Provider／Model、Token使用量、常用漢字検査結果を表示する。候補はProject、Editorファイル、Thread、SQLite、JSONへ保存せず、別の変換、Project切替、アプリ終了で失われてよい。常用漢字の制約はPromptだけに依存せず、Coreが公式の常用漢字集合に対して機械検査する。範囲外の漢字が一字でもあれば文字を列挙して反映を止め、自動置換や読みの推測はせず、ユーザーの候補編集を待つ。

変換開始時にはProject、ファイル相対パス、本文の選択位置、選択文字列を固定する。候補反映時に現在のファイルまたは固定範囲の本文が変わっていれば反映を拒否し、現在の本文を保護する。反映は明示ボタンで同じ選択範囲だけを一つのCodeMirror transactionで置換し、一回のUndoで元へ戻せる未保存変更とする。自動保存、Context更新、Prompt承認変更、通常会話送信は行わない。通信失敗、空応答、検査失敗でも元本文を変更しない。

変換RequestはCoreで同時に一件だけ許可する。入力検証後、Provider／Model検証を始める前に変換中状態を予約し、成功・失敗のどちらでも解除する。変換中はProject切替、通常のPrompt送信、二件目の変換をCoreとUIで拒否する。

Providerへ送る際、ProjectのSystem PromptはContext・User Input本文とは別の上位入力として渡す。ContextとUser Inputは、可視の外枠を含む本文として渡す。User Input Diffは元のUser Inputと送信直前のUser Inputだけを比較し、外枠などWorkbenchが組み立てた追加情報は最終Prompt全文で確認する。

既存Threadを続ける場合、OpenAI側の会話状態や `previous_response_id` には依存しない。ローカルSQLiteの成功済みMessage Snapshotから過去のUser PromptとAssistant Responseを復元し、ユーザーが「参照する」としたターンだけを古い順に送る。これらも最終Prompt全文と会話履歴欄に表示して承認対象にする。

参照設定の単位は、一回のUser Promptと対応するAssistant Responseを合わせたMessageターンとする。「参照しない」にしてもSnapshotは削除せず、Thread画面で引き続き全文を読める。設定はMessage IDに紐付けてSQLiteへ保存し、ユーザーが戻すまで今後の送信にも適用する。既存MVPデータを移行する際は全ターンを「参照する」とする。

組み立て時には実際に採用した過去Message IDもSnapshot候補へ保持する。参照設定を変えた後は以前の承認を無効にし、Coreも送信直前に現在の採用ターンと固定済み候補が一致するか再確認する。一致しなければProvider通信を始めない。

第2段階では、上記の送信候補をローカルで組み立て、内容が確認できることと明示的な承認を検証する。この段階ではProvider通信、APIキー読込み、モデル一覧取得を行わない。

承認後にSystem Prompt、選択Context、その順番・用途、User Input、正典宣言、Provider、Modelのいずれかが変われば、承認は無効になる。第3段階では、再承認された内容を固定してそのまま送信し、承認後に見えない変換・追加・削除を行わない。

## 5. 正典宣言メモ

正典宣言は、そのターンのPrompt優先度だけで消さない。正典化候補を忘れずに確認できるよう、Project単位の正典宣言メモを残す。

### 第3段階で保存する内容

- 正典宣言されたUser Input本文
- 宣言日時
- 元Thread・Messageへの参照
- 元Threadが削除されたかどうか

第3段階で送信に成功したとき、Message Snapshotにも正典宣言の印を保存し、Projectの正典宣言メモを追加する。Projectの正典宣言メモはThreadとは別のProject資産であるため、Threadを完全削除しても残す。Thread削除後は、元Threadへの参照を「削除済み」と表示する。

### 将来の正式な正典化

将来は、正典宣言メモを一覧で確認し、ユーザーが明示的にMarkdownへの反映を承認する機能を追加できるようにする。想定する手順は次のとおり。

1. 宣言時の本文と関連Contextを確認する。
2. 正典化する内容と保存先Markdownを選ぶ。
3. Markdownへの追記・更新内容を確認する。
4. ユーザーの承認後にだけ反映する。

AIによる査読を追加しても、候補やコメントを提示するだけで、正典化やMarkdown更新を自動実行しない。

### 正式正典化前の第一段階

正式なMarkdown更新に進む前に、正典宣言メモを忘れず再利用できる最小の操作を追加する。ユーザーはメモの全文・宣言日時・元Threadの状態を詳細表示し、元Threadが残っていれば元Messageターンを開ける。元ターンを開いた場合は現在の送信先Threadも切り替わるため、UIで明示し、以前の承認を無効にする。元Threadが削除済みでも、Project資産として保持されたメモ本文は確認とContext追加に利用できる。

正典宣言メモは自動的にPromptへ含めない。ユーザーが「今回のContextへ追加」を明示したときだけ、既存の順序付きContext一覧へ正典・参照用途として加える。通常のテキスト資料と同様に順番変更と削除ができるが、第一段階ではネガティブ用途へ変更しない。

UIから渡されたメモ本文は信頼せず、Prompt組立時にCoreが現在のProject IDとメモIDを使ってSQLiteから再取得する。別Projectのメモ、存在しないメモ、重複したメモは送信候補にできない。メモの追加・削除・順番変更は承認対象のContext変更として扱い、以前の承認を無効にする。

この段階では、正典Markdownの選択・追記・更新、処理済み状態への変更、AI査読を行わない。正典宣言メモは「正式正典」へ変わらず、今回の送信で参照する候補のままである。

## 6. PipelineとAI利用

MVP全体を通した基本Pipelineは次のとおり。

```text
Projectフォルダ選択
  → Markdown探索（除外フォルダを除く）
  → Context選択・順番・用途指定
  → 選択ファイルだけを読込み
  → Prompt組立
  → 送信内容の確認・承認
  → Provider送信
  → ResponseとSnapshotの保存
```

MVPの実行方式は、前処理をNONE、最終生成をREMOTEとする。AIを使わない処理を優先し、LOCALはProvider追加時以降に検討する。

これはMVP完成時点の基準である。MVP後の最初のProvider追加として、現在は後述のLM Studio Adapterを実装し、ユーザーがREMOTE／LOCALを明示選択する。前処理は引き続きNONEであり、自動Routingや自動昇格は行わない。

第2段階は、Project設定の保存、Prompt組立、送信候補の確認・承認までをローカルで検証して終える。第3段階で、承認済みの送信候補をKeychainから得たAPIキーでProviderへ送り、ResponseとSnapshotを保存する。

### 6.1 ProviderとModel

MVP第3段階の初期ProviderはOpenAIとし、初期Modelは `gpt-5.6-luna`（GPT-5.6 Luna）とする。

モデル一覧は、APIキー設定後またはユーザーが更新Commandを実行したときにProviderから取得する。取得結果と取得日時は `ProviderCache/openai-models.json` へ保存する。キャッシュの初期有効期間は **7 day** とし、`workbench-settings.json` と設定画面で日数を半角数字で直接変更できる。単位は `day` 固定である。

通常の画面・Commandでは、キャッシュ済み一覧の表示、文字列による簡単な絞り込み、明示的な更新を行えるようにする。Sora系列だけを一覧から除外し、それ以外はProviderから取得した識別子をそのまま表示する。送信可否は取得した名前から広く推測せず、公式資料を確認したModel IDの明示的な許可リストで決める。

MVP完成後の最初のクラウドModel解禁では、[公式OpenAI Model一覧](https://developers.openai.com/api/docs/models)で同じFrontier familyとしてResponses API対応を確認した `gpt-5.6-luna`、`gpt-5.6-terra`、`gpt-5.6-sol` の3件だけを文章送信可能にする。初期選択は引き続きLunaとする。Codex、画像、音声、Embedding、Moderation、旧世代などはキャッシュ一覧に表示できても、専用の入出力・確認UIを実装するまでは送信不可とし、Coreも拒否する。

GPT-5.6 Luna／Terra／Solへの文章送信は同じResponses API Adapterを使い、初期値を `reasoning.effort = low`、`max_output_tokens = 8192`、非ストリーミングとする。Provider側の保存を要求しない `store = false` を使い、会話継続に必要な履歴はローカルSnapshotから明示的に再送する。大きなAIラッパーは導入せず、Rustの `reqwest` で必要なHTTP通信だけを実装する。Model変更時は承認を無効にし、送信候補で選択Model IDを確認してから再承認する。

定期的なバックグラウンド更新は行わない。通信できない場合も、取得済みキャッシュがあればその情報と取得日時を表示する。キャッシュは再取得できる派生データであり、MVPでは部分削除を扱わない。

将来は、機械処理、LOCAL、無料枠、低価格API、高性能API、特殊用途Modelの順に必要十分な手段を検討できるよう、Provider境界を育てる。ただし、安全・プライバシー・予算上限を手動指定より優先し、送信先と最終Promptの人間による確認・承認を維持する。詳細は [MULTI_PROVIDER_VISION.md](MULTI_PROVIDER_VISION.md) を参照する。

Workbenchが確実な利用実績として扱う中心は、Providerから取得したToken数とする。料金を表示する場合は参考見積もりと明示し、最終的な請求額は人間が各ProviderのAPIダッシュボードで確認する。

#### 6.1.1 最初のLOCAL Provider境界

最初のLOCAL Providerは、このMac上でユーザーが起動するLM Studioとする。f-WorkbenchはLM Studio、Model、サーバーのインストール、起動、終了、ダウンロード、ロード、アンロード、設定変更を行わない。初期接続先は `http://127.0.0.1:1234` に固定し、任意URL、LAN公開先、MCP、Tool、外部Integrationを扱わない。停止中やModel未ロードの場合は、LM Studio側で準備するよう案内する。

`127.0.0.1` 固定は遠隔ホストへの誤送信を防ぐが、そのPortを待ち受けるプロセスがLM Studio本人であることまでは証明しない。API Tokenを追加しても、偽のServer側がTokenとContextを受け取れるため本人確認にはならない。LOCAL送信前は、ユーザーがLM Studioを起動していることを確認する信頼境界とし、UIも「LOCAL Server応答確認」と正確に表示する。暗号学的なローカルプロセス証明は現在の範囲外である。

Model一覧とロード状態はLM Studio Native APIから取得し、ロード済みのLLMだけを送信候補にする。生成は、System／User／Assistant履歴を保持できるOpenAI互換Chat Completions APIを使う。初期設定はReasoningオフ、非ストリーミング、最大出力512 Token、Timeout 5分とし、Temperatureは共通値として固定しない。LM Studio側の会話状態へ依存せず、Thread履歴はOpenAIと同様にローカルSnapshotから明示的に再送する。

Provider共通結果の最小項目は、Provider、Model、Response本文、取得できる場合のResponse ID、終了理由、input／output／reasoning／total Tokenとする。速度などProvider固有の統計は、この共通項目へ無理に含めない。

ProviderまたはModelを変えた場合は送信候補の承認を無効にする。Context上限へ収めるための自動削除、要約、短縮、無断のクラウド昇格は行わない。REMOTE Providerは確認済みの固定Endpointだけへ接続し、HTTP Redirectを追跡しない。HTTP通信が成功しても人間向けResponse本文が空白だけなら送信失敗とし、Threadへ保存しない。ただし送信先で処理済みの可能性があるため、承認は復活させず、自動再送しない。再送する場合は送信候補を再確認・再承認する。

LOCAL Provider導入時点では、`Local confidence` やクラウド昇格理由を得るための見えない追加Promptを送らない。これらは将来、Routing判断をユーザーが確認できる構造とともに実装する。

#### 6.1.2 二つ目のクラウドProvider境界

二つ目のクラウドProviderはxAIとし、初期Adapterで文章送信できるModelは公式識別子 `grok-4.3`（Grok 4.3）だけとする。取得したLanguage Model一覧は表示できても、別のGrok、画像生成、未知のModel IDはCoreとUIの完全一致許可リストで拒否する。xAIは無料枠を前提にせず、有料の手動選択先として表示する。

xAI AdapterはResponses APIを使い、Reasoning `none`、最大出力512 Token、非ストリーミング、`store = false`を初期固定値とする。Tool、検索、画像入力をRequestへ加えず、自動再試行もしない。System Prompt、参照対象の過去Thread Snapshot、今回のPromptを明示的に再送し、確認・承認・成功後Snapshot保存という既存Pipelineを変えない。料金の確定値はxAI Consoleで人間が確認する。

クラウドProviderの認証UIは一つの「Provider認証設定」にまとめるが、ユーザーが対象Providerを明示選択してから入力する。APIキー本文はProviderごとに別のmacOS Keychain項目へ保存し、Provider切替時と保存成功時に入力欄を空にする。設定JSON、SQLite、モデルキャッシュ、ログへキー本文を保存しない。モデル一覧キャッシュもProvider別ファイルとし、未知のProvider IDから任意のKeychain項目やファイルパスを作らない。

#### 6.1.3 QwenクラウドProvider境界

Qwenのクラウド接続先は、Model開発元の名前とホスティング先を混同しないため、Provider IDを `alibaba_model_studio`、表示名をAlibaba Cloud Model Studioとする。初期AdapterはJapan (Tokyo)リージョンに固定し、Consoleに表示されたWorkspace IDから公式のOpenAI互換Chat Completions接続先を組み立てる。Workspace IDは現行Consoleの `ws-...` または旧公式例の `llm-...` だけをCoreで許可し、任意URLやAPIキー形式の `sk-...` は拒否する。残りの文字もDNS名として安全な半角英小文字・数字・ハイフンに限定する。

最初に文章送信できるModelは公式識別子 `qwen3.7-plus`（Qwen 3.7 Plus）一件だけとする。OpenAI互換Chat Completionsへ、System／User／Assistant履歴と今回のPromptを明示的に送り、`enable_thinking = false`、最大出力512 Token、非ストリーミング、Tool／検索／画像入力なしで使う。Model一覧APIは推測で実装せず、確認済みの許可Model一件を静的表示する。

APIキーはAlibaba Cloud Model Studio専用のKeychain項目へ保存する。Workspace IDは秘密情報ではないため `workbench-settings.json` へ見える設定として保存する。Provider、Model、Workspace IDのいずれかが変わったら以前の承認を無効にし、Coreも送信直前にWorkspace IDが固定済み候補と一致することを確認する。

Alibaba Cloud Model StudioのAPI呼び出しは従量課金を基本として扱う。新規ユーザー無料枠はリージョン・Model・有効期限などの条件があり、東京WorkspaceのQwen 3.7 Plusへ適用されるとは表示・保証しない。Consoleの「無料枠のみ利用」などの停止設定もWorkbenchから取得・変更・保証できない。403で拒否された場合は権限・残高・停止設定などをConsoleで確認するよう案内し、Thread／Snapshotを保存せず、自動再送しない。料金の確定値は人間がAlibaba Cloud Consoleで確認する。

#### 6.1.4 Google GeminiクラウドProvider境界

Google GeminiはProvider IDを `google_gemini`、表示名をGoogle Geminiとする。最初に文章送信できるModelは、Stableの公式識別子 `gemini-3.6-flash` 一件だけとする。Google公式のOpenAI互換Chat CompletionsをRustの `reqwest` から直接利用し、System／User／Assistant履歴と今回のPromptを明示的に再送する。

初期設定はReasoning `minimal`、最大出力512 Token、非ストリーミングとする。Tool、Google検索、画像、音声、File API、GroundingをRequestへ加えず、自動再試行もしない。送信可否は取得したModel名から推測せず、UIとCoreの完全一致許可リストで決める。公式のOpenAI互換Models APIから取得した一覧は `ProviderCache/gemini-models.json` へ保存し、送信許可外のModelは表示だけに留める。

APIキーはGoogle Gemini専用のmacOS Keychain項目へ保存する。WorkbenchはAPIキーが無料枠か有料枠か、残量やレート上限を判定・保証しない。無料枠では送信内容がGoogle製品改善へ利用される条件であることをProvider選択画面に常時表示し、機密資料・正典資料を含む最終Promptの確認と明示承認を維持する。429などの失敗時はThread／Snapshotを保存せず、Google AI Studioで契約・割当を確認するよう案内する。

#### 6.1.5 Anthropic ClaudeクラウドProvider境界

Anthropic ClaudeはProvider IDを `anthropic_claude`、表示名をAnthropic Claudeとする。初期の文章送信許可Modelは、挙動を固定できる公式Snapshot ID `claude-haiku-4-5-20251001`（Claude Haiku 4.5）一件だけとする。短いAlias、Sonnet、Opus、未知のModel IDは公式Models APIの一覧へ表示できても送信しない。

初期AdapterはAnthropic公式Messages APIをRustの `reqwest` から直接利用する。ProjectのSystem Promptはtop-level `system`、参照対象のThread SnapshotはUser／Assistantの交互Message、今回のPromptは最後のUser Messageとして明示的に再送する。最大出力2,048 Token、非ストリーミングとし、Extended Thinking、Tool、検索、画像入力、Prompt CacheをRequestへ追加しない。失敗時の自動再試行も行わない。

APIキーはAnthropic Claude専用のmacOS Keychain項目へ保存する。公式Models APIから取得した一覧は `ProviderCache/anthropic-models.json` へ保存する。Workbenchはプリペイド残高、自動補充、利用上限、確定料金を取得・変更・保証しない。入力Contextも従量課金対象であることをProvider選択画面に常時表示し、残高と確定料金はClaude Consoleで人間が確認する。

Anthropic APIの標準的なデータ保持・学習利用条件は変更され得る外部条件として扱い、固定仕様とはみなさない。実装時点の公式案内ではAPI入出力は原則30日以内に削除され、APIデータは別契約がない限り学習に使わないとされている。ただし安全対策・法令対応などの例外があるため、最終Prompt全文の確認と明示承認を省略しない。

### 6.2 APIキー

初期対応OSであるmacOSでは、クラウドProviderのAPIキーをProvider別のmacOS Keychain項目へ保存する。APIキーの保存・更新・削除はUIのProvider認証設定画面から行い、Keychainへの読書きはCore側だけが担当する。

APIキー本文はUI、Project設定、SQLite、リポジトリ、ソースコードに保存・表示しない。UIには保存済みかどうかだけを表示し、削除操作ではKeychainから削除する。

## 7. ThreadとSnapshot

Threadは会話単位、Messageは一回分の送受信単位である。送信成功時、Message Snapshotには少なくとも次を残す。

- 元のUser Inputと差分
- 最終Prompt全文
- 選択Contextの本文、順番、状態、用途
- Provider、Model、送信日時
- Response
- 取得できる場合はinput／output／total Token

Snapshotを保存するため、後でMarkdownが変更・移動・削除されても、過去に送った内容を確認できる。Contextまたは参照Message IDの保存JSONが壊れている場合は空配列へ置き換えず、破損を明示してThread読込み・会話継続・書き出しを停止する。

新規送信では、Providerから正常な応答を得た後にだけThreadを自動作成する。Thread名は最初のUser Input先頭部分から作り、後から人が変更できる。料金はMVPでは計算・保存せず、Providerから返されたToken数だけを保存する。

送信候補の組立開始からCoreへ一件分の予約を置く。組立中はUser Input、Context、Provider／Model、System Prompt、Projectを変更できず、Coreへ直接届いた並行変更も拒否する。検証完了後は、その予約の所有者だけが固定候補を公開できる。これにより、変更前の非同期結果が後から確認画面へ復活することを防ぐ。

承認Tokenは、ローカルの送信前検証が終わりProvider通信を開始する瞬間にCoreが原子的に一度だけ消費する。同じTokenの並行呼出しを拒否し、Timeout、接続切断、HTTPエラー、応答形式不正、空白本文など、Provider側で処理済みか判別できない失敗でも承認を自動復活させない。これらはThread／Snapshotを作らず、再送には新しい候補確認と承認を必要とする。候補組立、送信、未保存応答の回復、ローマ字変換中はProject切替をCoreとUIの両方で拒否する。

Provider応答を正常に受け取った後でSQLite保存だけ失敗した場合は、「送信失敗」と一括表示しない。Response本文、Provider／Model、Token、保存エラーをUIへ返し、Coreの単一Pending slotに固定ID付きで保持する。ユーザーは応答をコピーでき、Providerへ再送せずSnapshot保存だけを再試行できる。保存は同じThread／Message／正典宣言メモIDと全不変Payloadの一致を確認して冪等に行い、最初のtransactionが実際には確定済みだった場合も重複や別応答の誤認を作らない。

同じアプリプロセス内でWebViewだけが再読込みされた場合は、Project復元、Keychain、モデルキャッシュなど他の初期化と独立してCoreのPendingを最優先で読取り、Projectを復元できなくてもコピー・保存だけ再試行・明示破棄を表示する。通常のウィンドウCloseとmacOSの `Command + Q` はTauriの終了Eventで停止し、保存または明示破棄が完了するまで終了させない。送信、保存回復、ローマ字変換など結果がメモリにだけ存在しうる処理中も同じく終了を止める。強制終了、SIGKILL、クラッシュ、OS停止、電源断は防げず、その場合Pendingは失われる。この耐障害性を必要とする場合は、将来の暗号化済みPending Journalとして別途設計する。

承認はUIの表示状態だけにしない。Coreは組み立て時点のSystem Prompt、会話履歴、Context本文、User Input、Provider、Modelを固定した送信候補として保持し、対応する明示承認を受けた候補だけを送信する。System Prompt保存、再探索、分類・設定変更、APIキー・Workspace ID変更、Thread削除・参照切替、Editor作成・保存ではCore自身が古い候補を無効にする。通信成功後は、Responseと固定済み候補をSQLite transactionでまとめて保存する。

Thread削除は、MVPではアプリ上で復元できない完全削除を意味する。ただし、Projectの正典宣言メモは別資産として残す。ストレージ媒体上の痕跡まで消去する物理的な完全消去は、MVPの保証対象外である。

### 7.1 MVP後のThread整理

Thread名は、ユーザーがUIで明示的に変更できる。名称は前後の空白を除いた1〜120文字とし、改行を許可しない。名称変更は会話内容・参照設定・承認済みPromptを変更しない。

Thread検索は現在の単一Project内だけを対象とし、Thread名、元・送信時のUser Input、最終Prompt Snapshot、Assistant Responseに対するローカル部分一致検索とする。検索語は200文字以内、結果は更新日時順で最大200件とする。MVP後の初期実装では全文検索インデックス、意味検索、RAG、AI判定を導入しない。

選択中のThreadは、ユーザーが保存先を選んだときだけ、人間が直接読める単一Markdownへ書き出せる。書き出しには次を含める。

- Thread名、ID、作成・更新時刻
- 参照／非参照にかかわらず全Messageターン
- 各ターンの現在の参照設定と、送信時に参照した過去ターン
- 元のUser Input、最終Prompt Snapshot、Assistant Response
- Provider、Model、Response ID、Token、正典宣言

APIキーはSQLiteに保存していないため書き出しにも含めない。自動書き出しや外部アップロードは行わない。Snapshot本文内のMarkdown記号を失わないよう、内容中のバッククォートより長いコードフェンスで囲む。

Project削除では、正典宣言メモ確認ポップアップを常に表示する。正典宣言メモがない場合も「0件」と表示し、特別な分岐を作らない。確認後はWorkbench側のProject設定、Thread、Snapshot、正典宣言メモを削除する。一方、参照元のMarkdownフォルダや外部リポジトリは絶対に削除しない。

## 8. UIとCommandの安全境界

MVPでは実UIを必須とし、次の三段階で検証する。

1. **Context選択UI**: Project選択、再帰探索、除外、Markdown選択、順番、参照／ネガティブ指定。画像はローカル一覧・プレビューの対象とするが送信しない。
2. **送信確認UI**: Project設定の保存と復元、Context本文、User Input Diff、最終Prompt、Provider／Modelの確認、明示的な承認。Provider通信は行わない。
3. **送信・履歴UI**: Keychain設定、モデル一覧取得、承認済みSnapshotのProvider送信、応答表示、Thread保存と再表示。

Command Paletteで実行できるのは、明示的な接頭辞を持つ予約済みCommandだけとする。未知のCommandはローカルでエラーとして扱い、Core・Provider・OSへ渡さない。通常のPrompt入力は任意の文字列を受け取るデータであり、Commandとして解釈しない。

最初のCommand Paletteは `Command` ボタンまたは `Command + K` で開く。Palette内の入力は、UIに静的登録された予約Commandの検索にだけ使い、自由文字列を実行する汎用Core CommandやOS Commandの入口は作らない。予約Commandは次の10個とする。

- `\project.open`: ユーザー操作でProjectフォルダを選ぶ
- `\project.rescan`: 現在の設定でProjectを再探索する
- `\thread.new`: 次回送信先を新しいThreadへ切り替える
- `\thread.open`: Thread検索欄へ移動し、人が開くThreadを選ぶ
- `\context.select`: Context資料の検索・選択欄へ移動する
- `\prompt.system`: System Prompt欄へ移動する
- `\prompt.input`: User Input欄へ移動する
- `\prompt.review`: 送信内容の確認エリアへ移動する
- `\provider.settings`: Provider／Model選択欄へ移動する
- `\data.open`: Workbenchデータフォルダを開く

第一段階の予約Commandは引数を受け取らない。Project未選択など実行条件を満たさないCommandは理由付きで無効表示する。未知の文字列は候補なしと表示するだけで、Prompt、Core、Provider、OSへ送らない。送信、承認、削除、APIキー変更、Provider／Model変更はPaletteから直接実行せず、従来の確認UIを通す。この境界により、将来Commandを追加するときも予約ID、入力検証、実行先を一件ずつ設計できる。

Editor行操作の第二段階だけは、現在開いている単一Editorへ作用する小さなローカル構文をCommand Palette内で受け付ける。許可するのは `L120`（120行目の先頭へ移動）、`L1~10`（1〜10行目の本文を両端込みで選択）、`LALL`（全文選択）、`LTOP`（文書冒頭へ移動）、`LEND`（文書末尾へ移動）の5形式とする。英字の大小は区別せず、入力全体の前後空白だけを除く。行番号は1始まりの正の整数とし、0、先頭ゼロ、内部空白、逆順、現在の総行数を超える値、安全に数値化できない巨大値を拒否する。

行構文の生文字列はCommand Paletteのローカル解析から外へ出さない。検証成功後は、行移動・範囲選択・全文選択・冒頭／末尾移動のいずれかを表す型付き操作だけを現在のCodeMirrorへ渡す。ファイルを開いていない場合、未知形式、入力途中、不正値は実行せず、Core、Provider、Prompt、OS、ファイル保存処理へ渡さない。行操作は選択と表示位置だけを変え、本文変更、保存、AI送信を起こさない。

MVPでは、AIにファイル操作、OSコマンド、外部サービス操作をさせない。AIの出力は文章として扱い、実行権限を持たない。

## 9. 未決定の事項

- shadcn/uiを使う最初の部品構成と、テーマ・色・余白などの具体的な見た目
- 各JSONについて、その時点の画面に必要な最小項目
- キャッシュ期限切れ時の表示文言
- Promptの見出し文言の最終表記と、ユーザーが設定するSystem Promptの内容
- 探索中に上限へ達した場合のポップアップ文言
- PNG/JPGの読込み失敗時の表示

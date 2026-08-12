# f-Workbench 決定記録

> この文書は、開発憲章と初期設計書を具体化するために合意した判断を短く残す。詳細な構造は [Architecture.md](Architecture.md) を参照する。

## 2026-08-06: MVPの基本方針

| ID | 決定 |
|---|---|
| D-001 | MVPでも実UIを作る。ただし一度で完成させず、Context選択、送信確認、送信・履歴の順に段階的に検証する。 |
| D-002 | MVPでは単一Projectのみを扱う。初期対応OSはmacOSとし、Windows対応は後回しにする。 |
| D-003 | Projectルート以下のMarkdownは再帰探索する。除外フォルダはProjectごとの設定として保持し、本文を読むのはユーザーが選んだMarkdownだけとする。 |
| D-004 | Markdownの正典ランク・ネガティブ指定はWorkbench側のProject設定で管理し、Markdown本文への記入を強制しない。未分類Markdownは自動選択しない。 |
| D-005 | 一回の送信で選んだContextには、ユーザー指定の順番と「参照」または「ネガティブ」の用途を持たせる。没設定をネガティブ指定に利用できる。 |
| D-006 | 外部AIへ送る前に、Markdownの名称・内容・順番、最終Prompt全文、Provider／Model、User Input Diffをユーザーが確認する。 |
| D-007 | MVPでは前処理をNONE、最終生成をREMOTEとする。AIによる自動選別・査読・正典化は実装しない。 |
| D-008 | Threadは送信時のContext本文を含むSnapshotを保存する。Thread削除はアプリ上で復元できない完全削除とする。 |
| D-009 | ユーザーが明示的に正典宣言したUser Inputは、Message Snapshotに印を残し、Project単位の正典宣言メモにも保存する。正典宣言メモは元Threadを削除しても残す。 |
| D-010 | APIキーはリポジトリ、Project設定、SQLite、ソースコードへ保存・ハードコーディングしない。macOSではKeychainへ保存し、設定UIから管理する。 |

## 2026-08-06: 初期技術選定

| ID | 決定 |
|---|---|
| D-011 | 軽さを重視し、初期デスクトップアプリの基盤としてTauriを採用する。UIはReact、TypeScript、shadcn/ui、Tailwind CSSを初期構成とする。テーマや部品構成は後から決める。 |
| D-012 | Thread、Message Snapshot、正典宣言メモは、Rustの `rusqlite` クレートを通じてSQLiteへ保存する。データベースは `~/Documents/f-Workbench Data/` に置き、CoreだけがSQLを扱う。Project設定は `project-settings.json` 、System Promptは `system-prompt.md` 、Providerのモデル一覧キャッシュは `ProviderCache/openai-models.json` として直接確認できる形で保存する。macOS KeychainはRustの `keyring` クレートからCoreのみが扱う。 |
| D-013 | 初期ProviderはOpenAI、初期Modelは `gpt-5.6-luna`（GPT-5.6 Luna）とする。Model一覧はユーザーの更新操作で取得し、取得日時つきの見えるJSONファイルへキャッシュする。初期有効期間は7 dayとし、設定画面または設定ファイルで日数を直接変更できる。定期更新と部分削除はMVPで扱わない。 |
| D-014 | System PromptはProjectごとに設定し、初期値は空とする。UIのCommandから編集画面へ移動でき、ユーザーに見えない固定System PromptはMVPで送信しない。 |
| D-015 | 隠しフォルダ・隠しファイル・シンボリックリンクは探索も表示もしない。他リポジトリはユーザーが明示的にProjectとして選ぶ。 |
| D-016 | 画像はローカルで一覧・プレビューできる対象として残すが、MVPではProviderへ送信しない。 |
| D-017 | Project削除時には正典宣言メモ確認を常に表示し、0件でも件数を表示する。確認後はWorkbench側のProjectデータを削除するが、参照元のMarkdownフォルダや外部リポジトリは削除しない。 |
| D-018 | Workbenchデータはソースコードや参照対象のリポジトリ外に置く。macOSでの初期既定位置は `~/Documents/f-Workbench Data/` とし、UIのCommandから開けるようにする。 |
| D-019 | Markdownとプレビュー対象画像の探索は、初期値で100件または200MBのどちらかに達したら止める。容量は対象ファイルの合計とし、1 MBは1,000,000 bytesとする。設定画面・設定ファイルから数値を直接変更でき、単位は件とMBで固定する。設定変更後は最初から探索し直す。設定・除外フォルダ選択・中止を選べる穏やかなポップアップを表示する。 |
| D-020 | Promptは自然言語の本文と、System Prompt、Contextの状態・役割・ファイル・本文、正典宣言の有無を示す可視の外枠で構成する。外枠の見出しの細かな文言は固定しない。ネガティブは役割情報だけで示し、Workbenchは追加の固定指示文を送らない。見えないSystem PromptやAI前処理は追加しない。 |
| D-021 | MVPの画像プレビューは `.png` と `.jpg` にする。元画像の縦横を基本20%、長辺が3,840px以上の4K級画像は5%に縮小し、縦横比は維持する。将来の拡張子は決めず、拡張できる構造だけ残す。画像をProviderへ送るのはMVPの範囲外とする。 |
| D-022 | JSONの項目名と検証規則を将来のために先回りして固定しない。各画面を作る時点で必要な最小項目だけを決め、設定形式を育てる。 |
| D-023 | Sora系列はModel一覧に表示しない。それ以外はProviderから取得した識別子をそのまま表示し、MVPでは能力を独自に分類・推測しない。送信できるのは `gpt-5.6-luna` だけとし、他の候補は将来対応としてUI・Coreの両方で無効化する。 |
| D-024 | Markdownの分類・用途は、Projectルートからの正規化した相対パスに紐付ける。Project内で移動・改名されてパスが変わった資料は、MVPでは自動追跡せず未分類として扱う。 |
| D-025 | JSON設定を直接編集して読み込めなくなっても、Workbenchは上書きしない。設定ファイルを開く・再読み込みを示し、初期化は別の明示操作とする。 |
| D-026 | Providerへは、ProjectのSystem Promptを本文とは別の上位入力として送り、ContextとUser Inputは可視の外枠を含む本文として送る。User Input DiffはUser Input同士だけを比較し、外枠を含む追加内容は最終Prompt全文で確認する。 |

## 2026-08-07: MVP第2段階の境界

| ID | 決定 |
|---|---|
| D-027 | MVP第2段階は、Project設定の保存、Prompt組立、正典宣言の表示、送信内容の確認・承認をローカルで検証する段階とする。Keychain、モデル一覧取得、Provider送信、Thread保存は第3段階に分ける。 |
| D-028 | 単一Project MVPでは、前回開いたProjectを記憶して次回起動時に復元する。参照先フォルダが存在しない、または読めない場合は再選択を案内する。 |
| D-029 | User Inputへの正典宣言は入力全体を対象とする初期値オフの明示的なUI操作とする。第2段階ではPrompt確認に表示し、Projectの正典宣言メモへの永続保存は第3段階の送信成功時に行う。 |
| D-030 | 送信候補の承認は明示操作とする。System Prompt、選択Context、その順番・用途、User Input、正典宣言、Provider、Modelのいずれかが変われば承認は無効になり、再承認が必要となる。第3段階では承認済みの内容そのものをSnapshotとしてProviderへ送る。 |

## 2026-08-08: MVP送信・履歴の確定

| ID | 決定 |
|---|---|
| D-031 | GPT-5.6 Lunaへの初期送信値は `reasoning.effort = low`、`max_output_tokens = 8192`、非ストリーミングとする。Responses APIへRustの `reqwest` で直接通信し、Provider側の保存を要求しない `store = false` を使う。 |
| D-032 | Threadは最初の送信成功時に自動作成し、先頭のUser Inputから初期名を作る。失敗時はThread・Snapshotを作らず、承認済み送信候補を再試行用に保持する。Thread名変更はMVP外とする。 |
| D-033 | MVPではProviderが返すinput／output／total TokenだけをMessage Snapshotへ保存し、料金計算は行わない。 |
| D-034 | 既存Threadの続きでは、ローカルSnapshotから成功済みの全User／Assistantターンを古い順に復元し、確認・承認対象として明示したうえで再送する。OpenAI側の隠れた会話状態には依存しない。指定ターンの参照解除は将来追加する。 |
| D-035 | UIの承認表示とは別に、Coreが組み立て時点の送信候補を固定して承認状態を保持する。送信成功後だけ、固定済み候補とResponseをSQLiteへ一括保存する。 |
| D-036 | モデル一覧は `GET /v1/models` の取得結果からSora系列を除外してJSONへ保存する。取得・更新はユーザーの明示操作だけで行い、キャッシュ更新失敗時は既存ファイルを上書きしない。 |

## 2026-08-08: MVP後のThread参照制御

| ID | 決定 |
|---|---|
| D-037 | 過去会話の参照切替は、一回のUser Promptと対応するAssistant Responseを合わせたMessageターン単位とする。非参照にしてもSnapshotは削除せず、将来の送信履歴からだけ外す。 |
| D-038 | ターンの参照状態と、各送信で実際に採用した過去Message IDをSQLiteへ保存する。既存データは全ターン参照として後方互換で移行する。 |
| D-039 | 参照状態を変えたらUIの承認を無効にし、CoreもProvider送信前に現在の参照ターンと固定済み候補を比較する。不一致の場合は外部通信を行わない。 |

## 2026-08-08: MVP後のThread整理

| ID | 決定 |
|---|---|
| D-040 | Thread名はUIから明示的に変更できる。前後空白を除いた1〜120文字とし改行は許可しない。名称変更はPrompt内容や承認状態へ影響させない。 |
| D-041 | Thread検索は現在のProject内SQLiteに対する単純な部分一致とし、Thread名、User Input、最終Prompt Snapshot、Assistant Responseを対象にする。検索語は200文字以内、結果は更新日時順で最大200件とし、検索インデックス・意味検索・AIは使わない。 |
| D-042 | Thread書き出しは、ユーザーが選んだ保存先への単一Markdownとする。参照外を含む全ターン、送信Snapshot、応答、参照履歴、Provider／Model／Token等を含め、APIキー・自動アップロード・自動書き出しは含めない。 |

## 2026-08-09: プレーンテキスト資料

| ID | 決定 |
|---|---|
| D-043 | `.txt` を `.md` と同じテキストContext候補として再帰探索する。`.txt` は変換や構文解釈をせずプレーンテキストとして読み、分類、参照／ネガティブ、順序、確認、Snapshotには `.md` と同じ安全境界を適用する。その他のテキスト拡張子は自動的に対象へ加えない。 |

## 2026-08-09: マルチProvider・コストRouting構想

| ID | 決定 |
|---|---|
| D-044 | MVP後は、機械処理、LOCAL、無料枠、低価格API、高性能API、特殊用途Modelの順に必要十分な手段を検討できる構造を目指す。固有のModel名・料金・無料枠は変化する候補として扱い、詳細は [MULTI_PROVIDER_VISION.md](MULTI_PROVIDER_VISION.md) に分離する。 |
| D-045 | RoutingではCoreの安全・プライバシー・絶対予算上限を、手動のProvider／Model指定より優先する。自動Routerを追加しても、高額Modelへの昇格と外部送信には理由表示と人間の承認を必要とする。 |
| D-046 | WorkbenchはProviderから取得したToken数を利用実績の中心として保存する。料金表示は参考見積もりとして区別し、確定請求額は人間が各ProviderのAPIダッシュボードを目視確認する。 |
| D-047 | Provider共通化は最小の入出力・Token・能力・データ利用条件・エラーに絞り、固有機能はAdapterへ隔離する。SKv2はProviderではなく、将来の画像生成指示Pipeline／Adapter候補として扱う。 |

## 2026-08-09: 最初のLOCAL Provider

| ID | 決定 |
|---|---|
| D-048 | 最初のLOCAL ProviderはM1 Mac上でユーザーが起動するLM Studioとする。f-WorkbenchはLM StudioやModelのインストール、起動・終了、ダウンロード、ロード・アンロード、設定変更を行わない。 |
| D-049 | 初期接続先は `127.0.0.1:1234` に固定し、任意URL、LAN接続、MCP、Tool、外部Integrationは扱わない。Model一覧はNative API、生成は会話履歴を渡せるOpenAI互換Chat Completions APIを使う。 |
| D-050 | LOCAL送信の初期値はReasoningオフ、非ストリーミング、最大出力512 Token、Timeout 5分とする。TemperatureはProvider共通値として固定しない。ロード済みLLMだけを送信候補にする。 |
| D-051 | Provider共通結果はProvider、Model、本文、任意のResponse ID、終了理由、input／output／reasoning／total Tokenを最小項目とする。Provider固有の速度統計は共通必須にしない。 |
| D-052 | Provider／Model変更時は承認を無効にする。Contextを自動削除・要約・短縮せず、クラウドへ自動昇格しない。HTTP成功でも本文が空なら失敗としてSnapshotへ保存せず、承認済み候補を残す。 |
| D-053 | LOCAL導入時点では `Local confidence` や昇格理由を得る見えない追加Promptを送らない。Routing判断記録は、送信内容を人間が確認できる構造と同時に追加する。 |

## 2026-08-09: 正典宣言メモ再利用の第一段階

| ID | 決定 |
|---|---|
| D-054 | 正式正典化の前に、正典宣言メモの全文・宣言日時・元Thread状態を詳細確認し、残っている元Messageターンを開き、明示操作で今回のContextへ追加できる第一段階を実装する。元ターンを開くと送信先Threadも切り替わることをUIで明示し、以前の承認を無効にする。 |
| D-055 | 正典宣言メモは自動でPromptへ含めない。追加されたメモは既存の順序付きContextへ正典・参照用途として入り、順番変更と削除はできるが、第一段階ではネガティブ用途へ変更しない。 |
| D-056 | Prompt組立時はUIのメモ本文を信頼せず、Coreが現在のProject IDとメモIDからSQLiteの本文を再取得する。別Project、存在しないID、同一メモの重複を拒否し、変更時は承認を無効にする。 |
| D-057 | 元Threadが削除済みでも、保持された正典宣言メモの詳細確認とContext追加は許可する。元ターンを開く操作だけを利用不可とする。この段階ではMarkdown更新、正式正典化、処理済み管理、AI査読を行わない。 |

## 2026-08-10: Command Paletteと予約Commandの第一段階

| ID | 決定 |
|---|---|
| D-058 | 最初のCommand PaletteはUI内の静的な許可リストとし、`Command + K` または画面上のボタンから開く。自由文字列をCore、Provider、OSへ渡す汎用実行口は作らず、未知の文字列はローカル検索の候補なしとして実行しない。 |
| D-059 | 第一段階の予約Commandは、Project選択・再探索、新規Thread・Thread選択導線、Context選択導線、System Prompt・User Input・送信確認・Provider設定への移動、Workbenchデータフォルダ表示の10個とする。引数は受け取らず、Project未選択などの条件不足は理由付きで無効表示する。 |
| D-060 | 送信、承認、削除、APIキー変更、Provider／Model変更はCommand Paletteから直接実行しない。予約Commandから送信確認へ移動できても、Prompt組立、全文確認、承認、送信の明示操作を省略できない。通常のUser InputはCommandとして解釈しない。 |

## 2026-08-10: GPT-5.6 Frontier Modelの解禁

| ID | 決定 |
|---|---|
| D-061 | D-023のLuna限定を段階的に更新し、OpenAIの文章送信で明示許可するModelを `gpt-5.6-luna`、`gpt-5.6-terra`、`gpt-5.6-sol` の3件とする。初期選択はLunaのままとし、UIとCoreの両方を完全一致の許可リストにする。 |
| D-062 | 3 Modelは同じResponses API Adapterを使い、Reasoning `low`、最大出力8,192 Token、非ストリーミング、`store = false`を共通初期値とする。Model変更は承認を無効にし、確認画面とSnapshotへ選択Model IDを残す。 |
| D-063 | Codex、画像、音声、Embedding、Moderation、旧世代および未知のModel IDは一覧表示できても文章送信には使わない。名前の部分一致で送信可否を推測せず、専用の入出力と確認UIを設計した段階で一件ずつ許可リストを更新する。 |

## 2026-08-10: xAIを二つ目のクラウドProviderとして追加

| ID | 決定 |
|---|---|
| D-064 | 二つ目のクラウドProviderはxAIとする。初期の文章送信許可リストは公式ID `grok-4.3` 一件だけとし、別Grok、画像生成、未知IDは一覧表示できても送信しない。無料枠を前提にせず、有料・手動選択として扱う。 |
| D-065 | xAIはResponses APIを使い、Reasoning `none`、最大出力512 Token、非ストリーミング、`store = false`を固定する。Tool、検索、画像入力、自動再試行は使わず、ローカルSnapshotからSystem／User／Assistant履歴を明示的に再送する。 |
| D-066 | OpenAIとxAIの認証画面はProvider選択式の共通UIにするが、APIキーはProvider別のmacOS Keychain項目へ分離する。キー本文はProvider切替時・保存成功時にUIから消し、JSON、SQLite、キャッシュ、ログへ保存しない。 |
| D-067 | モデル一覧の取得・キャッシュはProvider共通Commandを通すが、取得URL、応答形式、キャッシュファイル名はAdapter側の完全一致許可リストで決める。xAIはLanguage Models一覧を `ProviderCache/xai-models.json` へ保存する。 |

## 2026-08-10: QwenクラウドProviderを東京Workspaceへ接続

| ID | 決定 |
|---|---|
| D-068 | QwenのクラウドProvider IDは `alibaba_model_studio`、表示名はAlibaba Cloud Model Studioとする。初期リージョンはJapan (Tokyo)固定、送信許可Modelは `qwen3.7-plus` 一件だけとし、別Qwenや未知IDを拒否する。 |
| D-069 | 東京のWorkspace IDは接頭辞を固定せず、Consoleに表示された `ws-...` と旧公式例の `llm-...` を含むDNS名として安全な半角英小文字・数字・ハイフンだけを許可し、公式HostをCoreで組み立てる。任意URLは受け取らない。Workspace IDは `workbench-settings.json`、APIキーは専用のmacOS Keychain項目へ分離して保存する。`sk-ws...` は新形式APIキーとして区別する。 |
| D-070 | Qwen 3.7 PlusはOpenAI互換Chat Completionsを使い、Thinking off、最大出力512 Token、非ストリーミング、Tool／検索／画像入力なしとする。Thread履歴を明示的に再送し、既存の確認・承認・成功後Snapshot保存Pipelineを維持する。 |
| D-071 | Alibaba Cloud Model Studioは従量課金を基本として表示し、東京WorkspaceのQwen 3.7 Plusを無料とは表示・保証しない。無料枠・停止設定はリージョン、Model、アカウント、期限に依存するConsole側の状態として扱い、Workbenchから取得・変更しない。403時は権限・残高・停止設定などのConsole確認を案内し、失敗Snapshotを作らず承認済み候補を残す。 |
| D-072 | Provider／Modelに加えてWorkspace IDも承認対象とする。送信直前に現在値と固定済み候補をCoreで比較し、不一致なら外部通信前に再確認を要求する。確認済みのModel一覧APIがない間は、Qwen 3.7 Plus一件を静的表示し、推測した一覧取得やキャッシュを実装しない。 |

## 2026-08-10: Google GeminiクラウドProviderを追加

| ID | 決定 |
|---|---|
| D-073 | Google GeminiのProvider IDは `google_gemini` とし、初期の文章送信許可ModelはStableの `gemini-3.6-flash` 一件だけとする。別Gemini、Preview、画像・音声・Embeddingなどは一覧表示できても送信しない。 |
| D-074 | 初期Gemini Adapterは公式OpenAI互換Chat Completionsを使い、Reasoning `minimal`、最大出力512 Token、非ストリーミング、Tool／Google検索／画像／音声なしとする。System／User／Assistant履歴を明示的に再送し、既存の確認・承認・成功後Snapshot保存Pipelineを維持する。 |
| D-075 | Gemini APIキーは専用のmacOS Keychain項目へ保存する。公式OpenAI互換Models APIから取得した一覧は `ProviderCache/gemini-models.json` へ保存し、完全一致許可リストと取得一覧を分離する。 |
| D-076 | WorkbenchはGemini APIキーの無料／有料、残量、レート上限を判定・保証しない。無料枠では送信内容がGoogle製品改善へ利用される条件をUIへ常時表示し、429などの失敗時はSnapshotを作らずGoogle AI Studioで契約・割当確認を案内する。 |

## 2026-08-10: Anthropic ClaudeクラウドProviderを追加

| ID | 決定 |
|---|---|
| D-077 | Anthropic ClaudeのProvider IDは `anthropic_claude` とし、初期の文章送信許可Modelは固定Snapshot ID `claude-haiku-4-5-20251001`（Claude Haiku 4.5）一件だけとする。短いAlias、Sonnet、Opus、未知IDは一覧表示できても送信しない。 |
| D-078 | 初期Claude Adapterは公式Messages APIを使い、System Promptをtop-level `system`、Thread履歴をUser／Assistant Messageとして明示的に再送する。最大出力2,048 Token、非ストリーミングとし、Extended Thinking、Tool、検索、画像、Prompt Cache、自動再試行は使わない。 |
| D-079 | Claude APIキーは専用のmacOS Keychain項目へ保存する。公式Models APIから取得した一覧は `ProviderCache/anthropic-models.json` へ保存し、完全一致許可リストと取得一覧を分離する。 |
| D-080 | WorkbenchはAnthropicのプリペイド残高、自動補充、利用上限、確定料金を取得・変更・保証しない。入力Contextも従量課金対象であることをUIへ常時表示し、料金はClaude Consoleで人間が確認する。APIの保持・学習利用条件は外部条件として扱い、送信確認と明示承認を維持する。 |

## 2026-08-10: 安全な単一ファイル執筆Editor

| ID | 決定 |
|---|---|
| D-081 | 最初のEditorはCodeMirror 6を使い、選択中Project内の `.md`／`.txt` 一件だけを編集する。Project外、隠し項目、シンボリックリンク、未知の拡張子をCoreで拒否し、既存Project Scanのファイル・フォルダ一覧を再利用する。 |
| D-082 | 初期機能は新規ファイル作成、単一ファイル編集、標準Undo／Redo・Clipboard操作・全文選択・検索・行表示、手動保存、`Command + S`、未保存表示に限定する。自動保存、複数タブ、比較、改名・移動、新規フォルダ、Markdownプレビュー、AI自動編集は入れない。 |
| D-083 | Editor上限は5MB固定とする。新規ファイルはUTF-8・LF、初期拡張子 `.md`、選択肢 `.md`／`.txt` とし、同名を上書きしない。ファイル削除は次段階のmacOSゴミ箱方式まで延期し、完全削除を実装しない。 |
| D-084 | 保存は外部変更をRevisionで検知して競合時に停止し、通常時は同じフォルダの一時ファイルへの書込み完了後に元ファイルと入れ替える。未保存内容はContextへ送らず、作成・保存後はScanと選択Contextを同期して以前のPrompt承認を無効にする。 |

## 2026-08-10: Editor行操作と安全なCommand Palette

| ID | 決定 |
|---|---|
| D-085 | Editor行構文はCommand Palette内の `L<行>`、`L<開始>~<終了>`、`LALL`、`LTOP`、`LEND` の5形式だけとする。行番号は1始まり、範囲は両端を含み、英字の大小は区別しない。通常のUser InputやEditor本文をCommandとして解釈しない。 |
| D-086 | 0、先頭ゼロ、内部空白、逆順、現在の総行数を超える値、安全に数値化できない巨大値、未知形式をローカルで拒否する。ファイル未選択時も実行せず、理由をPalette内へ表示する。 |
| D-087 | Paletteの生入力はCore、Provider、Prompt、OS、保存処理へ渡さない。検証後の型付き行操作だけを現在のCodeMirrorへ渡し、カーソル・選択・表示位置だけを変更する。本文変更、自動保存、AI送信、ファイル操作は行わない。 |

## 2026-08-10: AI応答コピーの第一段階

| ID | 決定 |
|---|---|
| D-088 | 各Assistant応答へ「一ターン全文」と「選択部分」のコピーを追加する。一ターン全文は応答本文だけを対象とし、送信Prompt、Provider／Model表示、Token、別ターンを混ぜない。 |
| D-089 | 選択部分のコピーは、選択の開始・終了が同じAssistant応答本文内にある場合だけ許可する。別ターンや送信Snapshotをまたぐ選択、空選択、Clipboard API失敗はローカルで拒否・案内し、Snapshot、Thread、Editor、保持文章、Context、送信承認を変更しない。 |

## 2026-08-10: 単一保持文章の第一段階

| ID | 決定 |
|---|---|
| D-090 | 保持文章はUIメモリ内の単一スロットとし、AI応答本文、元本文、取得元Thread ID・名前、Message ID・Turn、Provider、Modelだけを持つ。上限は5,000,000 bytesとし、Project、SQLite、JSON、Snapshot、ログへ保存せず、アプリ終了時とProject切替時に消去する。 |
| D-091 | Editor領域は自由タブではなく、固定の「本文」「保持文章」を切り替える。将来Diffを追加しても最大三表示とし、複数ファイルタブへ拡張しない。第一段階では取得元付きの読取り表示までとし、編集は次段階へ分ける。 |
| D-092 | 保持済み文章の置換と消去は、OSダイアログに依存しないインライン二段階確認後だけ行う。保持・置換・消去はMessage Snapshot、Project文書、Context、Prompt承認を変更せず、Provider通信を開始しない。 |
| D-093 | 保持文章は保存なしで編集でき、Undo／Redoだけを明示提供する。元の応答と異なる内容は「編集済み」と表示し、編集内容とUndo履歴は置換・消去・Project切替・アプリ終了時に破棄する。Project保存、元Message Snapshot変更、自動保存は行わない。 |
| D-094 | 保持文章から本文への反映は、現在の単一選択へ適用するボタン一個に限定する。空選択ならカーソル挿入、範囲選択なら置換とし、冒頭・末尾・行範囲は既存Command Paletteで位置を決める。反映は一回のUndoで戻せる未保存変更とし、保持文章を残したまま本文へ移動する。自動保存、Context・Prompt承認変更、Provider通信は行わず、Editor未選択、複数選択、反映後5,000,000 bytes超過は拒否する。 |
| D-095 | 保持文章をAIで使う初期方式は専用Context化ではなく、明示ボタンで既存User Input末尾へMarkdown引用として追加する。取得元Thread・Turn・編集済み状態を可視表示し、元入力と保持文章を残す。追加時は正典宣言をオフに戻して送信候補・承認を解除し、既存の最終Prompt確認と承認を省略しない。自動送信はせず、追加後5,000,000 bytes超過は拒否する。 |
| D-096 | Romaji会話補助は「自動／今回使う／使用しない」の三択とし、Coreの高確度ローマ字判定または人の明示指定でだけ一時System instructionを追加する。元User InputとProject保存済みSystem Promptは変更しない。判定結果、ON／OFF、追加文面、実効System Promptを送信確認へ表示し、承認済み候補へ固定してSnapshot保存する。指示は内容へ日本語で応答させるもので、明示されない逐語翻訳を要求しない。 |
| D-097 | ローマ字→日本語変換はEditorの単一選択と明示操作だけを対象とし、5,000文字を上限とする。通常会話とは別のProvider／Modelを使い、既定は読み込み済みLOCAL Model（Qwen 3.5 9Bを優先）とする。REMOTEへ自動昇格せず、明示選択時は課金可能性とダッシュボード確認を表示する。 |
| D-098 | 変換通信へ送るのは固定の変換専用System Promptと選択本文だけとし、Project System Prompt、Context、Thread履歴、前後本文を送らない。候補は固定Diff表示のメモリ内だけに保持し、編集可能にする。 |
| D-099 | 常用漢字はCoreで機械検査し、範囲外の漢字を列挙して反映を止める。自動置換や読みの推測は行わない。反映時は開始時に固定したProject・ファイル・範囲・原文が現在も一致する場合だけ、一つのtransactionで置換して一回のUndoを保証する。自動保存、Context更新、通常会話送信は行わない。 |

## 2026-08-10: 公開前ピアレビューの安全境界

| ID | 決定 |
|---|---|
| D-100 | 承認TokenはProvider通信開始時にCoreが原子的に一度だけ消費する。同じTokenの並行送信を拒否し、Timeout、接続切断、HTTPエラー、応答形式不正、空白本文など送信先で処理済みか判別できない失敗でも承認を復活させず、自動再送しない。再送には候補の再確認・再承認を必要とする。この決定はD-032、D-052、D-071の「失敗時に承認済み候補を残す」という一般則を上書きする。 |
| D-101 | Provider応答取得後にSQLite保存だけ失敗した場合は、応答本文・Provider／Model・Token・保存エラーをUIへ返し、Coreの単一Pending slotへ固定ID付きで保持する。Providerへ再送しない「Snapshot保存だけ再試行」、応答コピー、明示破棄を提供し、固定Thread／Message／正典宣言メモIDによる冪等保存でtransaction確定後の読込み失敗にも重複を作らない。送信中・Pending中はProject切替をCoreとUIで拒否し、同一プロセス内のWebView再読込みではPending表示を復元する。アプリ終了時は失われるため終了警告を出す。 |
| D-102 | System Prompt保存、再探索、分類・設定変更、APIキー・Workspace ID変更、Thread削除・参照切替、Editor作成・保存ではCore自身が古い送信候補を無効にする。承認の安全境界をUI状態だけに依存させない。 |
| D-103 | Project選択時にルートのシンボリックリンクを拒否し、正規パスとUnixのdevice／inodeをSessionへ固定する。探索、Context読込み、Editor、画像Previewの前後でIdentityを再確認し、差替えを検知したら停止する。最後の確認直後に同一ユーザーが差し替える微小な競合を完全排除するdirectory-handle基準I/Oは、現在のmacOS MVPへ複雑性を増やさず将来検討とする。 |
| D-104 | Editor保存は一時ファイルの書込み・同期を完了してから、Projectルート、対象パス、現在本文のRevisionを再確認し、直後に置換する。通常の外部保存競合を止める窓を最小化するが、最後の確認とOS置換命令の間の非協調プロセス競合を完全排除したとは表示しない。設定JSON、System Prompt、Providerモデルキャッシュも一時ファイル同期後の原子的置換へ統一する。 |
| D-105 | Project IDは従来の下位32-bit・8桁から64-bit・16桁へ広げる。正典宣言メモにもProjectルートを保存し、旧設定とSQLiteはルート完全一致時だけ冪等移行する。別ルート混在、新旧設定フォルダ併存、設定不一致、削除済みThread由来で帰属を証明できない旧正典宣言メモでは自動統合せず停止する。 |
| D-106 | Context表示・Prompt組立・Editor読込みは上限+1 byteの限定読込みを使い、探索後に増えたProjectファイルも現在の選択合計上限で拒否する。SnapshotのContext／参照Message ID JSONが不正または配列以外なら空扱いせず、Thread読込み・会話継続・書き出しを停止する。Provider応答は空白だけの本文も失敗とする。 |
| D-107 | Tauri WebViewは本番CSPで自身の資産、Tauri IPC、画像Data URL、CodeMirror用Styleだけを許可し、開発CSPにだけVite localhost／WebSocketを追加する。LM Studio接続は `127.0.0.1:1234` 固定を維持するが、Port応答はプロセス本人確認ではない。UIはLOCAL Server応答確認と表示し、ユーザーが自分でLM Studioを起動したことを確認する。暗号学的なローカルプロセス証明は現段階で保証しない。 |
| D-108 | D-069のWorkspace ID検証を安全側へ更新し、Alibaba Cloud Model Studioの現行 `ws-...` と旧 `llm-...` の接頭辞だけをCoreで許可する。APIキー形式の `sk-...` と任意接頭辞は、非秘密の設定JSONや接続先表示へ誤保存しないよう拒否する。 |
| D-109 | ローマ字→日本語変換はCoreで同時に一件だけ実行する。変換中は通常送信とProject切替をCore／UIで止め、二重課金、別Projectへの候補混入、途中切替による応答喪失を避ける。 |
| D-110 | D-002／D-028の「単一Project」は、同時にactiveなProjectを一件へ限定する意味とする。複数Projectの一覧・同時管理は行わないが、ユーザーが別フォルダを明示選択してactive Projectを切り替えることは現在の仕様に含む。 |
| D-111 | 送信候補の非同期組立にはCoreの一件予約を置き、組立中は候補へ影響する変更とProject切替をCore／UIで拒否する。検証完了後は予約中の処理だけが固定候補を公開し、変更前のContext、入力、Provider、Modelを含む古い結果の復活を防ぐ。 |
| D-112 | D-101のPending回復を強化し、WebView再読込み時はProject・Keychain・モデルキャッシュ等の初期化と独立してPendingを最優先で復元する。Projectを復元できなくてもコピー・保存だけ再試行・明示破棄を表示する。通常CloseとmacOSの `Command + Q` はTauriの終了Eventで停止し、Pending解決前や結果待ち処理中は終了させない。強制終了、SIGKILL、クラッシュ、OS停止、電源断は防げない残余リスクとする。 |
| D-113 | Project画像Previewは探索時サイズを信用せず、現在のProject容量上限までの限定読込みと、縦横各16,384px・同時割当て256MiBのDecode上限を適用する。REMOTE ProviderのHTTP ClientはRedirectを追跡せず、固定Endpoint以外へ認証情報や本文を転送しない。 |
| D-114 | Pending Snapshotの保存だけ再試行で既存Message IDを検出した場合は、Project／Thread IDだけで保存済み扱いにせず、固定したPrompt、Context JSON、Provider応答、Token、正典宣言メモを含む全不変Payloadの一致を検証する。不一致はID衝突または保存データ改変として停止し、Pending応答を消さない。 |
| D-115 | 公開前に既存GitHub履歴を書き換える旧方針は廃止し、作業保存用リポジトリと公開用リポジトリを分離する。公開用は確認済みの現在ファイルだけから新しい履歴を開始し、作業用のBranch・Tag・個人パスを含む旧履歴を持ち込まない。GitHubではソースと文書を公開し、人間がビルド・確認したアプリ成果物はユーザーのサイトから別に配布する。 |

## 未決定として残すこと

- shadcn/uiを使う最初の部品構成と、テーマ・色・余白などの具体的な見た目
- 各JSONについて、その時点の画面に必要な最小項目
- キャッシュ期限切れ時の表示文言
- Promptの見出し文言の最終表記
- 探索中に上限へ達した場合のポップアップ文言
- PNG/JPGの読込み失敗時の表示

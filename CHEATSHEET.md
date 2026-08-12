# f-Workbench 人間用チートシート

> まず安心ポイント: Dockから消えた、または開いていたウィンドウを閉じた場合でも、リポジトリと実装は消えません。下の起動コマンドで、いつでも新しいアプリを開けます。

## いちばん簡単な起動方法

1. macOSの「ターミナル」を開く。
2. ターミナルで、このリポジトリを置いたフォルダへ移動して起動する。

```bash
cd /path/to/f-Workbench
npm run tauri dev
```

`/path/to/f-Workbench` は、自分のMac上にある実際のフォルダへ置き換えます。

しばらく待つと、**f-Workbench** のウィンドウが開きます。これは開発用の起動方法です。

## 初回だけ、または起動エラーが出たとき

次を順に実行してから、もう一度起動します。

```bash
cd /path/to/f-Workbench
npm install
npm run tauri dev
```

`npm install` は、アプリを動かすための部品をそろえる操作です。毎回行う必要はありません。

## 終了方法

- 通常はアプリの赤いCloseボタン、または `command` + `Q` を使います。
- AI送信、Snapshot保存だけ再試行、ローマ字変換などの処理中は、安全のため終了を止めます。処理結果を確認してから、もう一度終了してください。
- **未保存AI応答** がある間は終了できません。**Snapshot保存だけ再試行**、**応答全文をコピー**、確認付きの **一時保持を破棄** のいずれかを先に行います。
- Editorだけが未保存の場合は、本当に終了するかを確認します。
- ターミナルの `control` + `C`、macOSの強制終了、クラッシュ、OS停止、電源断はアプリの終了保護を通りません。未保存AI応答やEditor変更がある間は使わないでください。

次回は、もう一度 `npm run tauri dev` を実行すれば起動できます。

## 基本の使い方

### Command Palette

画面上部の **Command** ボタン、またはキーボードの `command` + `K` で開きます。操作名または `\project.open` のような予約IDを入力して絞り込み、矢印キーで選び、Enterで実行できます。Escapeで閉じます。

画面移動Commandは、Project選択・再探索、新規Thread・Thread選択、Context選択、System Prompt・User Input・送信確認・Provider設定への移動、データフォルダ表示だけを予約しています。これらは引数を受け取りません。

EditorでMarkdown／TXTを開いている間は、次の行操作だけを追加で使えます。英字は小文字でも構いません。

- `L120`: 120行目の先頭へ移動
- `L1~10`: 1〜10行目を両端込みで選択
- `LALL`: 全文選択
- `LTOP`: 文書冒頭へ移動
- `LEND`: 文書末尾へ移動

行番号は1始まりです。0、先頭ゼロ、内部空白、逆順、現在の総行数を超える指定は実行しません。行操作はカーソルと選択範囲だけを変え、本文変更、保存、Context追加、AI送信を行いません。

一致しない文字列は実行されず、Core、AI Provider、macOSへも送られません。**送信、承認、削除、APIキー変更、Provider／Model変更をPaletteから直接行うことはできません。** これらは今までどおり、内容が見える画面で確認して操作します。

1. **フォルダを選ぶ** で、創作資料が入ったフォルダを選ぶ。
2. Markdown／TXT資料を選び、右側で順番と **参照／ネガティブ** を決める。
3. 必要なら資料の分類を **正典／非正典／未審査／没** に変える。
4. 下の **System Prompt** は必要なときだけ書いて保存する。空でもよい。
5. 左上の **Provider / Model** を選ぶ。
   - **OpenAI (REMOTE)**: **Provider認証設定** でOpenAIを選び、APIキーを入力して **Keychainへ保存** を押す。必要なら **Model一覧を更新** する。文章送信ではGPT-5.6 Luna（コスト優先）、Terra（品質とコストの中間）、Sol（高品質・高コスト）を選べる。料金の確定値はOpenAI APIダッシュボードで確認する。
   - **xAI (REMOTE・有料)**: **Provider認証設定** でxAIを選び、xAI APIキーを保存する。最初はGrok 4.3だけ送信できる。Reasoning none、最大出力512 Token、Tool／検索／画像入力なし、`store=false`固定。料金の確定値はxAI Consoleで確認する。
   - **Alibaba Cloud / Qwen (REMOTE・料金要確認)**: **Provider認証設定** でAlibaba Cloud Model Studioを選ぶ。Model Studio Console右上の東京Workspaceに表示されたWorkspace ID（現行例 `ws-...`、旧公式例 `llm-...`）をそのまま保存し、APIキーはKeychainへ保存する。`sk-ws...` は新形式のAPIキーなのでWorkspace ID欄へ入れない。最初はQwen 3.7 Plusだけ送信でき、Thinking off、最大出力512 Token、Tool／検索／画像入力なし。東京利用は従量課金の可能性があり、無料枠・停止設定・確定料金はAlibaba Cloud Consoleで確認する。
   - **Google Gemini (REMOTE・契約条件要確認)**: **Provider認証設定** でGoogle Geminiを選び、Google AI Studioで取得したAPIキーをKeychainへ保存する。必要ならModel一覧を更新する。最初はGemini 3.6 Flashだけ送信でき、Reasoning minimal、最大出力512 Token、Tool／Google検索／画像／音声なし。無料枠では送信内容がGoogle製品改善へ利用されるため、機密資料・正典資料を含む場合は最終Promptを特に確認する。
   - **Anthropic Claude (REMOTE・従量課金)**: **Provider認証設定** でAnthropic Claudeを選び、APIキーをKeychainへ保存する。必要ならModel一覧を更新する。最初は固定SnapshotのClaude Haiku 4.5だけ送信でき、Thinking off、最大出力2,048 Token、Tool／検索／画像／Prompt Cacheなし、自動再試行なし。入力Contextも課金対象なので、残高・自動補充・確定料金はClaude Consoleで確認する。
   - **LM Studio (LOCAL)**: 先にLM StudioでLocal Serverを起動し、使うLLMをロードする。アプリで **ロード状態を再確認** を押してから、表示されたModelを選ぶ。APIキーは不要。
6. 新しい会話なら **新しいThread**、続きなら既存Threadを選ぶ。
   - 過去ターンの **参照から外す** を押すと、その送受信はThreadに残したまま今後のPromptへ含めない。この設定は戻すまで続く。
   - **参照に戻す** で、いつでも今後の会話履歴へ戻せる。
   - Thread名横の鉛筆ボタンで名前を変更できる。日本語入力では変換を確定した後にもう一度Enter、または **Thread名を保存** で確定する。Escapeで取り消す。
   - 上部の検索欄では、Thread名・入力・送信Snapshot・AI応答を検索できる。検索結果は入力欄のすぐ下に件数と一覧で表示され、×ボタンで解除する。
   - **Markdown書き出し** は、参照外を含むThread全体を、選んだ場所へ人間向けのMarkdownとして保存する。
   - Assistant応答の **一ターン全文** は、その応答本文だけをクリップボードへコピーする。文章を選択して **選択部分** を押すと、同じAssistant応答内の選択箇所だけをコピーできる。別ターンや送信Snapshotをまたぐ選択はコピーしない。
   - **正典宣言メモ** を開いてメモを選ぶと、全文を詳細確認できる。元Threadが残っていれば **元ターンを開く**、今回の送信で使うなら **今回のContextへ追加** を押す。元ターンを開くと、次回の送信先もそのThreadへ切り替わる。
   - 追加した正典宣言メモは **選択したContext** で順番変更・削除できる。正典・参照用途で固定されるが、正式正典への昇格やMarkdown更新はまだ行わない。
7. **User Input** に今回AIへ伝えたいことを書く。必要なら「この入力を正典として宣言する」をオンにする。
   - Romajiで会話する場合は **Romaji会話補助** を選びます。通常は **自動（推奨）** のままで、高確度のRomajiだけに一時System instructionを追加します。誤判定時は **使用しない**、自動判定されない入力へ明示適用する場合は **今回使う** を選びます。元のUser InputとProjectに保存したSystem Promptは書き換えません。
8. **送信候補を組み立てる** を押す。
   - Romaji会話補助欄で、モード、自動判定、ON／OFF、追加される一時System instruction全文を確認します。ONの場合は最終Prompt全文のSystem Prompt節にも同じ文面が表示されます。
9. 選択したテキスト資料の本文、過去の会話、差分、最終Prompt全文、Provider、Model、接続先、生成設定を確認する。
10. 問題なければ **この内容を承認する**、続けて **承認済み内容を送信する** を押す。

内容を一文字でも変えると承認が外れるため、もう一度確認できます。**送信を開始すると承認は一回分だけ消費されます。** Timeoutや接続エラーでもProvider側で処理済みの可能性があるため、自動再送も「そのまま再試行」も行いません。再送する場合は送信候補を組み立て直し、内容と料金発生の可能性を確認して再承認してください。

AI応答は届いたのにSQLite保存だけ失敗した場合、画面上部に **AI応答は届きましたが、Snapshotだけ未保存です** と表示されます。WebViewだけの再読込みなら、ProjectやProvider設定の復元に失敗しても同じアプリ内で回復表示を戻します。通常Closeと `command` + `Q` はPendingを解決するまで止まります。**Snapshot保存だけ再試行** または **応答全文をコピー** を選んでください。この操作ではProviderへ再送しません。不要と判断した場合だけ、確認後に一時保持を破棄できます。強制終了、`control` + `C`、クラッシュ、電源断では保護できません。

## 執筆Editor

テキスト資料一覧の **編集** を押すと、選択中Project内のMarkdown／TXT一件をEditorで開きます。新規作成では、探索済みの非除外フォルダ、ファイル名、`.md`／`.txt` を選びます。同名ファイルは上書きしません。

- `Command + S`: 手動保存
- `Command + F`: Editor内検索
- `Command + Z`: Undo
- `Shift + Command + Z`: Redo
- コピー／貼り付け／切り取り／全文選択: macOS標準操作
- `Command + K`: Command Paletteから行移動・範囲選択

自動保存はありません。**未保存**表示がある間の文章はContextやAIへ送られません。保存時は外部変更を確認してから一時ファイル経由で入れ替えます。外部変更が見つかった場合は上書きせず、編集中の内容を画面に保持します。Editorで開ける一件の上限は5MBです。ファイル削除、改名、移動、複数ファイルタブは実装していません。

執筆Workspaceは固定の **本文／Diff／保持文章** を切り替えられます。Assistant応答の **保持文章にする** を押すと、その応答一件を取得元Thread・Turn・Provider／Model付きで一時表示します。保持文章はその場で編集でき、**元に戻す／やり直す** または `⌘Z`／`⇧⌘Z` を使えます。保存機能はありません。別の応答へ置き換える場合と消去する場合は二段階確認が必要です。保持文章とUndo履歴はProjectや履歴へ保存されず、アプリ終了時とProject切替時に消えます。元のAssistant応答は変わりません。

保持文章の **カーソル位置へ挿入** を押すと、本文Editorの現在位置へ一回の未保存変更として反映します。本文に選択範囲がある場合はボタンが **選択範囲を置換** に変わります。冒頭・末尾・行範囲は先にCommand Paletteで位置を決めてから、同じボタンを使います。実行後は本文へ移動し、`⌘Z` 一回で戻せます。保持文章は残り、自動保存やAI送信は行いません。

保持文章の **User Inputへ引用追加** を押すと、取得元Thread／Turnと編集済み状態を示す見出し、各行へ `> ` を付けた本文を、既存User Inputの末尾へ追加します。追加後もUser Inputと保持文章は編集できます。安全のため正典宣言はオフに戻り、古い送信候補・承認は解除されます。自動送信は行わないため、通常どおり最終PromptとProvider／Modelを確認して承認してください。

### ローマ字→日本語変換

本文Editorで変換したいRomajiを一範囲だけ選び、**選択を日本語へ** を押します。空選択、複数選択、5,000文字超過は開始しません。

初期値はLM Studioで読み込み済みのLOCAL Modelです。Qwen 3.5 9Bがあれば優先します。REMOTEへは自動で切り替えません。REMOTEを選んだ場合は、料金が発生する可能性とDashboard確認の案内を表示し、もう一度明示確認した後だけ送信します。

変換AIへ送るものは、固定の変換指示と選択したRomajiだけです。Project System Prompt、Context、Thread履歴、選択外の前後本文は送りません。

結果は **Diff** に表示されます。

- 左側: 変換開始時の元Romaji
- 右側: 編集可能な日本語候補
- 上部: 使用したProvider／ModelとToken
- 候補欄: 常用漢字検査

常用漢字外の文字が残っている場合は、文字を表示して本文反映を止めます。Workbenchは読みを推測して自動置換しないため、候補を人間が修正します。変換開始後に本文・ファイル・Projectが変わった場合も反映しません。

問題がなければ **選択範囲へ反映** を押します。本文は未保存状態になり、`⌘Z` 一回で元のRomajiへ戻せます。候補の作成や反映だけでは自動保存・Context更新・通常会話送信を行いません。

APIキーを消したい場合は **Provider認証設定** で対象Providerを選んでから **Keychainから削除** を押します。OpenAI、xAI、Alibaba Cloud Model Studio、Google Gemini、Anthropic Claudeのキーは別々に保存され、Workbenchの設定JSONやSQLiteへAPIキー本文は保存しません。QwenのWorkspace IDだけは秘密情報ではないため `workbench-settings.json` で直接確認できます。

Qwen送信が403で止まった場合、権限・残高・ユーザーがConsoleで有効にした停止設定など複数の原因が考えられます。Workbenchは無料枠や課金状態を判定せず、課金設定も変更しません。Alibaba Cloud Consoleで契約・利用状況を確認してください。失敗した送信はThread／Snapshotへ保存されず、承認は復活しません。再送する場合は送信候補を再確認・再承認してください。

LM Studioへの接続先は、このMac自身を示す `127.0.0.1:1234` 固定です。ただし、このPortの応答だけではプロセスがLM Studio本人かまでは証明できません。f-WorkbenchはLM StudioやModelを勝手に起動・終了・ロードしないため、自分でLM Studioを起動したことを確認してから **ロード状態を再確認** を押してください。LOCAL送信はReasoningオフ、非ストリーミング、最大出力512 Tokenです。

## 設定ファイルの場所

資料フォルダそのものには、Workbenchの設定を書き込みません。macOSでは次の場所です。

```text
~/Documents/f-Workbench Data/
```

アプリ内の **データフォルダを開く** からも確認できます。

- `workbench-settings.json`: 前回開いたProject、探索上限、Alibaba Cloud Model Studioの東京Workspace IDなど
- `ProjectSettings/.../project-settings.json`: 除外フォルダと資料の分類
- `ProjectSettings/.../system-prompt.md`: ProjectごとのSystem Prompt
- `ProviderCache/openai-models.json`: OpenAIのModel一覧キャッシュ
- `ProviderCache/xai-models.json`: xAIのLanguage Model一覧キャッシュ
- `ProviderCache/gemini-models.json`: Google GeminiのModel一覧キャッシュ
- `ProviderCache/anthropic-models.json`: Anthropic ClaudeのModel一覧キャッシュ
- `f-workbench.sqlite3`: Thread、Message Snapshot、正典宣言メモ

設定JSONを直接編集して壊してしまった場合、Workbenchは勝手に上書きしません。アプリの「データフォルダを開く」から内容を確認・修正して、**再読み込み** してください。

## 現在はまだできないこと

- 許可リスト外の追加Provider Modelや、専用対応していないクラウドModelへの実送信
- LOCAL／REMOTEの自動選択や、自動的なクラウド昇格
- LM Studioの自動起動・Model管理、Windows／LAN経由のLOCAL接続
- Tokenからの料金計算、画像・音声入力

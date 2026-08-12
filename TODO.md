# TODO

## 公開前に必須

- [x] 旧方針: 個人パスを含む現在のGitHub側旧履歴を、確認済みのローカル履歴で置き換えて公開する（2026-08-12、作業保存用リポジトリと公開用リポジトリを分離する方針へ変更したため廃止）
- [x] 公開専用の新しいリポジトリ `f-Workbench_for_Mac_Release` を作る。確認済みの現在ファイルだけから新しい公開履歴を開始し、作業保存用リポジトリのBranch・Tag・旧履歴は持ち込まない
- [x] 公開専用リポジトリへ最初に送るファイル一式で、個人パス、APIキー、秘密情報、ローカル成果物が含まれないことを再監査する
- [ ] 公開専用リポジトリと、ユーザーのサイトで配布する人間ビルド済みアプリを別の配布物として管理する

## 完了: 設計の基本軸

- [x] 開発憲章・Non-Goals・用語・Architecture・決定記録を整備する
- [x] Tauri、React、TypeScript、shadcn/ui、Tailwind CSSを初期構成として選ぶ
- [x] Core、Context、Provider、Thread、保存先の責務を定める

## 進行中: MVP第1段階 — Contextを選んで確認する

- [x] macOSでTauriアプリを起動できるようにする
- [x] 任意の単一Projectフォルダを選ぶ
- [x] Markdown／TXTを再帰探索し、隠し項目・シンボリックリンク・除外フォルダを避ける
- [x] 探索上限（初期値100件／200MB）と穏やかな案内を実装する
- [x] 選択したMarkdown／TXTだけを読み、Contextの順番と参照／ネガティブを指定する
- [x] PNG／JPGのローカルプレビューを実装する
- [ ] 実際の創作資料フォルダで、操作感と探索ルールを確認する

## 実装済み: MVP第2段階 — ローカルで送信内容を確認する

- [x] Project設定ファイルと除外・分類の保存を実装し、前回の単一Projectを再起動後に復元する
- [x] System Prompt、Context、User Inputから最終Promptを組み立てる
- [x] User Input全体に対する、初期値オフの正典宣言切替を実装する
- [x] User Input Diffと最終Prompt全文の確認画面を実装する
- [x] 明示的な承認を実装し、承認後に内容が変わった場合は承認を無効にする
- [x] 第2段階ではProvider通信を行わず、承認された送信候補をローカルで確認する
- [x] 実際の創作資料フォルダで、Context選択から確認・承認までの操作感を確認する

## 実装済み: MVP第3段階 — 送信と履歴

- [x] macOS KeychainのAPIキー設定・更新・削除を実装する
- [x] OpenAIのModel一覧キャッシュと、GPT-5.6 Lunaへの送信を実装する
- [x] Coreで固定した送信候補の明示承認と、Provider通信開始時に一度だけ消費する境界を実装する
- [x] `rusqlite` によるThread・Message Snapshot・正典宣言メモの保存
- [x] 過去の成功ターンを全文確認して継続送信する
- [x] Threadの再表示と完全削除（正典宣言メモは保持）
- [x] 実際のOpenAI APIキーで、モデル一覧取得・初回送信・継続送信・失敗後の再確認を確認する（成功2ターンの入力Token合計5,524がOpenAI APIダッシュボードと一致）

## 実装済み: 公開前ピアレビュー修正

- [x] 承認TokenをProvider通信開始時にCoreで原子的に消費し、同一Tokenの並行二重送信を拒否する
- [x] Timeout・接続切断・HTTPエラー・空白応答では承認を復活させず、自動再送しない
- [x] Provider成功後のSQLite保存失敗を共通送信失敗と分離し、応答表示・コピー・固定IDによるSnapshot保存だけ再試行・明示破棄を実装する
- [x] 同じアプリ内でWebViewが再読込みされても、他の初期化と独立してCoreの未保存応答を最優先で回復UIへ復元する。Projectを復元できない場合もコピー・保存だけ再試行・明示破棄を表示する
- [x] 未保存AI応答やProvider結果待ち処理がある間は、Tauriの通常CloseとmacOSの `Command + Q` をCore状態に基づいて停止する。強制終了・クラッシュ・電源断は残余リスクとして案内する
- [x] 送信中と未保存応答の回復中は、CoreとUIの両方でProject切替と新規送信を止める
- [x] 送信候補の非同期組立をCoreで一件予約し、組立中の入力・Context・Provider／Model・Project変更と、古い候補結果の復活を止める
- [x] System Prompt、再探索、分類・設定、APIキー・Workspace、Thread参照、Editor作成・保存の変更でCoreの古い承認候補を無効にする
- [x] Projectルートの正規パスとUnix device／inodeをSessionへ固定し、ルート差替えを操作前後で拒否する
- [x] Editor一時ファイル完成後にRevisionとファイル世代を再確認し、読込み中の外部atomic差替えも検知してから置換する競合テストを追加する
- [x] 設定JSON、System Prompt、Providerモデルキャッシュを原子的な一時ファイル置換へ統一する
- [x] Project IDを64-bit・16桁へ拡張し、正典宣言メモへProjectルートを保持して、帰属不能な旧メモを自動混入させない冪等移行を追加する
- [x] Context／Editorを限定読込みにし、探索後に巨大化した選択ファイルの現在合計上限を検証する
- [x] Snapshot JSON破損を空扱いせず、空白だけのProvider応答も失敗にする
- [x] 本番／開発CSPを分け、LM Studio localhost接続の本人確認限界をUI・Architecture・Non-Goalsへ記録する
- [x] Qwen Workspace IDを `ws-...`／`llm-...` に限定し、APIキー形式 `sk-...` の非秘密設定への誤保存を拒否する
- [x] ローマ字変換をCoreで一件ずつに限定し、変換中の通常送信・Project切替・二重課金経路を止める
- [x] Snapshot保存だけ再試行時は既存Message IDの全不変Payloadと正典宣言メモを照合し、別応答や改変データを保存済みと誤認しない
- [x] 画像Previewを現在の容量・寸法・メモリ上限で限定読込みし、REMOTE ProviderのHTTP Redirectを無効にする
- [ ] 実画面でSQLite保存だけを意図的に失敗させ、応答コピー、保存だけ再試行、明示破棄、Project切替停止を確認する。通常データを壊さない安全なテスト手順を先に用意する
- [ ] 上記Pending状態で、赤いCloseボタンと `Command + Q` が停止し、WebView再読込み後も応答をコピーでき、保存または明示破棄後だけ通常終了できることを実画面で確認する

## 実装済み: MVP後のThread操作

- [x] 指定Messageターンの参照／非参照切替（Snapshotは保持。実API送信で非参照ターンの除外と入力Token `3,009 → 851` を確認）
- [x] Thread名を明示操作で変更する
- [x] Thread名・User Input・最終Prompt・Responseをローカル部分一致検索する
- [x] 参照外を含む全Thread Snapshotを単一Markdownへ書き出す

## 実装済み: 最初のLOCAL Provider境界

- [x] Provider共通結果の最小項目を、Provider、Model、本文、任意のResponse ID、終了理由、input／output／reasoning／total Tokenとして定義する
- [x] OpenAI送信結果をProvider共通結果へ寄せ、既存Snapshotとの互換性を保つ
- [x] LM Studio Native APIからロード済みLLMだけを取得し、OpenAI互換Chat Completions APIで送信するAdapterを実装する
- [x] LOCAL接続を `127.0.0.1:1234` に固定し、Reasoningオフ、非ストリーミング、最大出力512 Token、Timeout 5分を適用する
- [x] Provider／Model変更時に承認を解除し、確認画面へ接続先と生成設定を表示する
- [x] LOCAL応答の終了理由とreasoning TokenをSQLite Snapshotへ保存する
- [x] f-Workbenchの画面からLM Studio上のQwen 3.5 9Bへ実送信し、応答とToken Snapshotを確認する（input 29／output 48／reasoning 0／total 77、終了理由 `stop`）

## 実装済み: 正典宣言メモ再利用の第一段階

- [x] 正典宣言メモの全文・宣言日時・元Thread状態を詳細確認する
- [x] 元Threadが残っている正典宣言メモから、宣言元Messageターンを開いて強調表示する
- [x] 正典宣言メモを、明示操作で今回の順序付きContextへ正典・参照用途として追加する
- [x] Prompt組立時にCoreがProject IDとメモIDから本文を再取得し、別Project・存在しないメモ・ネガティブ用途を拒否する
- [x] テストProjectの正典宣言メモ1件で、詳細確認・元ターン表示・Context追加・送信候補確認の実画面操作を確認する
- [ ] 正典化する内容と保存先Markdownを選び、差分確認と明示承認後に正式正典へ反映する

## 実装済み: Command Paletteと予約Commandの第一段階

- [x] `Command + K` または画面上のボタンでCommand Paletteを開閉する
- [x] 明示的な `\` 接頭辞を持つ10個の予約Commandだけを許可リストへ登録する
- [x] 操作名・予約ID・関連語によるローカル絞り込み、矢印選択、Enter実行、Escape終了を実装する
- [x] 未知の文字列を実行せず、Core・Provider・OSへ渡さないことを画面へ明示する
- [x] Project未選択など実行条件を満たさないCommandを、理由付きで無効表示する
- [x] 送信・承認・削除・APIキー変更・Provider／Model変更を直接実行せず、既存の確認UIへ戻す
- [x] 実画面で、既知Command、未知文字列、Project未選択時、キーボード操作を確認する

## 実装済み: GPT-5.6 Frontier Modelの選択・送信

- [x] OpenAI Model選択へGPT-5.6 Luna／Terra／Solを追加し、役割の目安を表示する
- [x] UIとCoreで、3件の完全一致許可リストを検証する
- [x] 選択したModel IDをResponses APIリクエスト、確認画面、Snapshotへ引き継ぐ
- [x] 3 ModelでReasoning low、最大出力8,192 Token、非ストリーミング、`store = false`を維持する
- [x] Model変更時に以前の送信候補・承認を無効にする
- [x] Codex、画像、音声、Embedding、Moderation、旧世代、未知IDを表示のみに保つ
- [x] GPT-5.6 Terraを実APIへ送信し、送信候補とThread SnapshotのModel ID一致、Response／Tokenを確認する（input 5,458／output 2,843／reasoning 27／total 8,301、終了理由 `completed`）
- [x] GPT-5.6 Solを実APIへ送信し、送信候補とThread SnapshotのModel ID一致、Response／Tokenを確認する（input 6,259／output 4,243／reasoning 41／total 10,502、終了理由 `completed`）

## 実装済み: 二つ目のクラウドProvider境界（xAI）

- [x] Provider選択式の共通認証UIを実装し、OpenAI／xAIのAPIキーを別々のmacOS Keychain項目へ保存する
- [x] Provider別のModel一覧取得・JSONキャッシュを実装し、xAI Language Modelsを `xai-models.json` へ保存する
- [x] UIとCoreで `xai`／`grok-4.3` の完全一致許可リストを実装する
- [x] xAI Responses API AdapterをReasoning none、最大出力512 Token、非ストリーミング、`store = false`、Toolなしで実装する
- [x] OpenAI／LM Studioと同じ確認・承認・Snapshot・Token記録Pipelineへ接続する
- [x] 実際のxAI APIキーでModel一覧取得とGrok 4.3への1ターン送信を行い、送信候補・Thread Snapshot・xAI Consoleの利用記録を目視確認する（input 196／output 12／reasoning 0／total 208、終了理由 `completed`）

## 実装済み: QwenクラウドProvider境界

- [x] Alibaba Cloud Model StudioをProviderとして分離し、東京Workspace IDから固定の公式接続先だけを組み立てる
- [x] APIキーをProvider専用Keychain項目、Workspace IDを見えるWorkbench設定へ分離して保存する
- [x] UIとCoreで `alibaba_model_studio`／`qwen3.7-plus` の完全一致許可リストを実装する
- [x] Qwen Chat Completions AdapterをThinking off、最大出力512 Token、非ストリーミング、Toolなしで実装する
- [x] Workspace ID変更時に承認を無効にし、Coreも外部通信直前に固定済み候補との一致を再確認する
- [x] 403では権限・残高・ユーザー設定などのConsole確認へ案内し、Workbenchは無料利用を保証せず、失敗Snapshotを保存しない
- [x] 実際のAlibaba Cloud Model Studio APIキーと東京WorkspaceでQwen 3.7 Plusへ1ターン送信し、送信候補・Thread Snapshot・Tokenを目視確認する（input 30／output 37／reasoning 不明／total 67、終了理由 `stop`）

## 実装済み: Google GeminiクラウドProvider境界

- [x] Google Geminiを独立Providerとして追加し、APIキーを専用Keychain項目へ保存する
- [x] 公式OpenAI互換Models APIからModel一覧を取得し、`gemini-models.json` へキャッシュする
- [x] UIとCoreで `google_gemini`／`gemini-3.6-flash` の完全一致許可リストを実装する
- [x] Gemini Chat Completions AdapterをReasoning minimal、最大出力512 Token、非ストリーミング、Tool／検索／画像／音声なしで実装する
- [x] 無料枠のデータ利用条件をProvider選択画面へ常時表示し、Workbenchが契約・残量を保証しないことを明示する
- [x] 実際のGemini APIキーでGemini 3.6 Flashへ1ターン送信し、送信候補・Thread Snapshot・Tokenを目視確認する（input 19／output 54／reasoning 不明／total 73、終了理由 `stop`）

## 実装済み: Anthropic ClaudeクラウドProvider境界

- [x] Anthropic Claudeを独立Providerとして追加し、APIキーを専用Keychain項目へ保存する
- [x] 公式Models APIからModel一覧を取得し、`anthropic-models.json` へキャッシュする
- [x] UIとCoreで `anthropic_claude`／`claude-haiku-4-5-20251001` の完全一致許可リストを実装する
- [x] 公式Messages API Adapterを最大出力2,048 Token、非ストリーミング、Thinking／Tool／検索／画像／Prompt Cache／自動再試行なしで実装する
- [x] 入力Contextも従量課金対象であり、残高・自動補充・確定料金はClaude Consoleで確認することをUIへ常時表示する
- [x] 実際のAnthropic APIキーでClaude Haiku 4.5へ短い1ターン送信を行い、送信候補・Thread Snapshot・Tokenを目視確認する（input 34／output 66／reasoning 不明／total 100、終了理由 `end_turn`）。Claude Consoleは自動補充オフを事前確認済み

## 次期実用化候補: 簡易ファイラ・執筆Editor

### 第1段階: Project内の文章を安全に編集する

- [x] Editorの安全境界をArchitecture／DECISIONSへ記録する（選択中Project内の `.md`／`.txt` だけを書込み対象とし、Project外、隠しフォルダ、シンボリックリンクへ書き込まない）
- [x] CodeMirror 6の必要な基本部品だけを採用し、既存Project一覧／単一Editor／既存AI・Thread画面を分離したまま行き来できるUIにする
- [x] 既存Project一覧と探索済みフォルダ選択を再利用し、安全なファイル名の `.md`／`.txt` を新規作成できるようにする
- [x] 単一ファイルを開き、文章編集、Undo／Redo、コピー／貼り付け／切り取り、全文選択、行番号・総行数表示を利用できるようにする
- [x] 手動保存と `Command + S`、未保存表示、別ファイル・Project・再探索・画面を離れる前の保存確認を実装する。初期は自動保存しない
- [x] Editorで開いているファイルの外部変更をRevision不一致として検出し、無断の上書きを停止して未保存内容を保持する
- [x] 外部変更の検出後、Editor内の二段階確認を経て外部版を再読込みできるようにする
- [x] 実画面で「新規作成 → 編集 → 保存 → 再読込」と、外部変更時の上書き停止・未保存内容保持・外部版再読込みを確認する
- [ ] Editorで開いているファイルが外部で移動・削除された場合の警告と、編集内容を保持・退避する操作を実利用前に決める。別名保存は必要性を確認してから追加する
- [ ] ファイル削除は初期段階では完全削除せずmacOSのゴミ箱へ移し、未保存内容と削除対象を確認してから実行する
- [x] 作成・保存後にProject Scan、Context選択、分類情報を安全に同期し、保存済み本文だけを送信候補へ使う。削除同期は削除機能と同時に実装する

### 第2段階: 行操作と安全なCommand Palette

- [x] Editor内キーワード検索を実装する
- [x] 1始まりの行番号による指定行移動・範囲選択を実装する
- [x] Command Palette内だけで `L120`（指定行へ移動）、`L1~10`（両端を含む範囲選択）、`LALL`（全文選択）、`LTOP`（冒頭移動）、`LEND`（末尾移動）を扱う予約構文を追加する
- [x] 行番号Commandは正の整数と現在の総行数で検証し、0、先頭ゼロ、内部空白、巨大数、未知文字列、逆順、範囲外をCore／Provider／OSへ渡さずローカルエラーにする
- [x] 実画面で5種類の正常系、Editor未選択、0、先頭ゼロ、逆順、範囲外、未知文字列が期待どおりになることを確認する

### 第3段階: AIとEditorを明示操作でつなぐ

#### AI応答と保持文章

- [x] AI応答コピーの安全境界をArchitecture／DECISIONSへ記録し、Snapshot、保持、挿入、保存、AI再送信から分離する
- [x] 保持文章の安全境界をArchitecture／DECISIONSへ記録し、表示・編集・消去・Context変換を別々の明示操作にする
- [x] 各Assistant応答へ「一ターン全文」を追加し、一回の明示操作でその応答本文だけをOSクリップボードへコピーする。ThreadやSnapshotは変更しない
- [x] 各Assistant応答内で人が選択した文章だけをコピーする。空選択、別ターン、送信Snapshotをまたぐ選択は拒否する
- [x] 実画面で一ターン全文と、同一Assistant応答内の部分選択コピーを確認する
- [x] 実画面で空選択と、別ターン・送信Snapshotをまたぐ選択が拒否されることを確認する
- [ ] Clipboard API失敗時の案内は例外処理を実装済み。macOS権限やWebViewを無理に壊さず、安全に失敗を再現できるテスト環境が用意できた場合に確認する
- [x] Editor領域へ固定の「本文」「保持文章」切替を追加し、将来の「Diff」を含めても最大三表示に限定する。自由なタブ追加や複数ファイルタブにはしない
- [x] 各Assistant応答へ「保持文章にする」を追加し、応答本文と取得元Thread／Provider／ModelをWorkbench内の単一保持欄へ格納する
- [x] 既存の保持文章がある場合は無断で置換せず、インライン二段階確認後だけ新しい応答へ置き換える
- [x] 保持文章の全文、取得元Thread／Turn／Provider／Model、文字数・容量を読取り表示する
- [x] 保持文章を保存なしで編集できるようにし、Undo／Redoを提供する。編集後は元のAI応答Snapshotを変えず「編集済み」と表示する
- [x] 保持文章をインライン二段階確認後に明示消去できるようにする
- [x] 保持文章はメモリ内だけに置き、アプリ終了時とProject切替時に消去する。Project、SQLite、設定JSON、ログへ自動保存しない
- [x] 保持文章は単一スロットだけとし、複数保持、履歴、自由追加を実装しない方針をNon-Goalsへ記録する
- [x] 保持文章の上限をEditorと同じ5MBに固定し、超過時は既存の保持文章を壊さずローカルで拒否する
- [x] 実画面でAI応答の保持、本文／保持文章切替、取得元表示、既存保持の置換確認、消去確認、Project切替・再起動時消去を確認する
- [x] 実画面で保持文章の編集、編集済み表示、ボタンとキーボードによるUndo／Redoを確認する
- [ ] 5MB超過時に現在の保持文章を壊さず編集を拒否することを、安全に用意できるテストデータで確認する
- [ ] 「クリップボードから取り込む」は人が押したときだけテキストを読み、内容を表示して保持する。バックグラウンド監視、自動取込み、画像・ファイル取込みは行わない
- [ ] クリップボードの権限拒否、空文字、非テキスト、5MB超過を穏やかに案内し、既存の保持文章とEditorを変更しない
- [x] クリップボードの自動監視・自動取込みを実装しない方針をNon-Goalsへ記録する

#### 次段階: 保持文章をEditorへ明示挿入

- [x] 保持文章からProjectファイルを直接作る機能は実装せず、既存の単一Editorへ人が明示操作した場合だけ反映する方針に限定する
- [x] 初期の「専用挿入を作らない」方針を変更する前に、対象、Undo、5MB上限、未保存、手動保存、Context同期の境界をArchitecture／DECISIONSへ記録する
- [x] ボタン一個で、空選択なら保持文章を現在のカーソル位置へ挿入し、範囲選択ならその範囲を保持文章で置換する
- [x] 冒頭・末尾・行範囲は既存Command Paletteで位置・範囲を決めて同じボタンを使い、用途別ボタンや予約Commandを追加しない
- [x] 四操作はいずれも一回のUndoで戻せる未保存変更とし、自動保存、Context更新、AI送信を開始しない
- [x] 実画面でカーソル挿入、選択置換、Palette経由の冒頭・末尾挿入、一回のUndo、保持文章が残り本文が未保存になることを確認する
- [x] 実画面でEditor未選択時に反映ボタンが無効になることを確認する
- [x] 実画面で複数選択時に反映ボタンが無効になり、本文を変更しないことを確認する
- [ ] 反映後5MB超過時に本文を壊さず拒否することを、安全に用意できる自動テストで確認する
- [x] Editor保存に成功した場合だけ選択中Contextを保存済み本文へ更新し、古い送信候補・承認を無効にする。未保存の挿入内容は送信候補へ含めない

#### 保持文章をUser Inputへ引用追加

- [x] 保持文章の自動再送信・User Inputへの自動転記は行わず、人が明示ボタンを押した場合だけ既存User Inputへ追加する方針を記録する
- [x] 専用Context種別を増やさず、取得元Thread／Turn／編集済み状態の見出しと、各行へ `> ` を付けた保持文章をUser Input末尾へ追加する
- [x] 既存User Inputと保持文章を残し、追加時は正典宣言をオフ、古い送信候補・承認を解除してUser Input欄へ移動する
- [x] 引用追加だけではPrompt組立・送信を開始せず、通常の最終Prompt全文、Provider／Model確認、承認を必須とする
- [x] 実画面で既存入力の保持、複数行・空行の引用、取得元・編集済み表示、正典宣言解除、承認解除、保持文章が残り、自動送信しないことを確認する
- [x] 引用追加後のUser InputをGPT-5.6 Lunaへ実送信し、通常の確認・承認経路で応答を得られることを確認する。Markdown引用の解釈範囲はModelの自然言語判断であり、安全境界とは扱わない
- [ ] 引用追加後5MB超過時にUser Inputを壊さず拒否することを、安全に用意できる自動テストで確認する
- [ ] 選択した単語の意味を質問する機能は、保持文章または必要な周辺文脈をUser Inputへ引用追加した後だけ利用できるように設計する

### 第4段階以降: 比較と任意変換

- [ ] 本文と保持文章を比較する必要が生じた場合だけ固定のDiff表示を検討する。Editor領域は本文・Diff・保持文章の最大三表示とし、自由タブや複数ファイルタブへ拡張しない

#### Romaji会話補助

- [x] Qwen 3.5 9BへSystem Promptと三種類のRomaji入力を直送し、内容理解、日本語応答、固有名詞のカタカナ化、理解不能時の安全な再入力依頼を確認する
- [x] User Input全文が高い確度でローマ字の日本語と判断できる場合だけ、ローカル機械処理でRomaji会話補助候補とする。普通の英文、日本語、意味不明・短い入力、過大入力では自動発動しない
- [x] 「自動／今回使う／使用しない」の三択を用意し、発動時だけスペース、`,`、`.`を手掛かりに日本語で内容へ応答する一時System instructionを追加する
- [x] 一時System instructionには、固有名詞は原則カタカナ、漢字は常用漢字のみ、迷う語はかな書き、理解不能時は日本語入力を促す方針と、検証済みの分割例を含める
- [x] ユーザーが明示しない限り「そのまま日本語へ翻訳せよ」は追加せず、元のRomaji User InputとProject保存済みSystem Promptを書き換えない
- [x] モード、自動判定、補助ON／OFF、追加System instruction、実効System Promptを送信確認へ表示し、通常の候補固定・確認・承認・Snapshot経路を必須とする
- [x] 実画面の自動モードで検証済みRomaji入力がON、通常英文・日本語・意味不明・短い入力がOFFになることを確認する
- [x] 実画面で「今回使う」と「使用しない」、モード変更時の承認解除、元User Inputの差分なし、Project System Promptが保存上書きされないことを確認する
- [x] LM Studio／Qwen 3.5 9BへWorkbenchから実送信し、日本語で内容へ応答すること、Project指示と一時指示と元RomajiがSnapshotへ残ることを確認する（Token: input 315 / output 124 / reasoning 0 / total 439）
- [x] OpenAI／GPT-5.6 Lunaへ同じProject指示・Romaji入力・一時指示を実送信し、元入力を変えず自然な日本語応答を得てSnapshotへ残ることを確認する（Token: input 360 / output 27 / reasoning 0 / total 387）

#### ローマ字→日本語変換

- [x] Editorの単一選択と明示ボタンに限定し、常時監視や選択だけでのAI送信を行わない設計を確定する。空選択・複数選択・5,000文字超過は開始前に拒否する
- [x] 通常会話とは別の変換Provider／Modelを使い、読み込み済みLOCAL Modelを既定、Qwen 3.5 9Bを優先、REMOTEへの自動昇格なしとする設計を確定する
- [x] REMOTEを明示選択した場合は、料金が発生する場合があることと確定料金はProviderダッシュボードで確認することを表示する設計を確定する
- [x] 変換通信へ固定の専用System Promptと選択本文だけを送り、Project System Prompt、Context、Thread履歴、前後本文を送らない設計を確定する
- [x] 本文・Diff・保持文章の固定三表示を実装し、元Romaji、編集可能候補、Provider／Model、Token、常用漢字検査をDiffへ表示する
- [x] 変換開始時のProject・ファイル・選択位置・選択本文を固定し、途中変更後の反映を拒否する
- [x] LOCAL Providerで専用変換を実行し、失敗・空応答で本文を変更しない
- [x] 候補をメモリ内だけで編集可能にし、文化庁の常用漢字2,136字を基にCoreで範囲外の漢字を機械検出・列挙し、該当時は反映を止める
- [x] 明示確定後だけ固定した選択範囲を一つのtransactionで置換し、一回のUndoで戻せる未保存変更にする
- [x] REMOTE Providerを明示選択した場合だけ警告を経て変換できるようにし、Coreでも確認済みフラグがなければ拒否する
- [x] 実画面でLOCAL変換、候補編集、常用漢字検査、途中変更拒否、一回Undo、REMOTE警告を確認する
- [x] Qwen 3.5 9Bで `honnzitu ha seitenn nari.` → `本日は晴天なり。`、`Ohayou gozaimasu.kyou no tyousi ha ikaga?` → `おはようございます。今日の調子はいかが？` を実変換し、固定例と言い換え禁止の追加後に精度が改善したことを確認する

## 将来（MVP外）

- 詳細な方針と段階順序は [MULTI_PROVIDER_VISION.md](MULTI_PROVIDER_VISION.md) を参照する。
- [ ] 追加Provider／特殊用途Model、参考費用、警告予算、絶対上限を一度に増やさず、小さな画面単位へ分ける
- [ ] Windows機で検証するLOCAL Provider／Modelと、Mac版から変える必要がある接続境界を決める
- [ ] LOCAL Provider導入時に、各処理の `Local confidence`、`Cloud escalation reason`、`Estimated cloud cost` の意味・算出方法・記録タイミングを決める（confidenceは正答率ではなく、ローカル完結判断の参考値として扱う）
- [ ] 各処理について、用途カテゴリ、ローカル完結／クラウド昇格、Provider／Model、上記3項目をローカルへ軽量に記録する。クラウド送信後はToken実績と参考費用を区別し、確定料金は人間がAPIダッシュボードで確認する
- [ ] 月単位・用途カテゴリ単位で、ローカル完結率、クラウド昇格率・理由、Token量、参考費用、Provider／Model導入前後の変化を確認できる集計を追加する
- [ ] 上記の判断記録をユーザーが閲覧・書き出し・削除できるようにし、Prompt本文を統計用に重複保存しない
- [ ] xAI実API確認後、共通化しすぎた部分とxAI固有差分を振り返る
- [ ] 手動Routing Presetを実装した後に、自動Routerの要否を判断する
- [ ] SKv2 v2の入出力と公開境界を確認し、画像Provider送信とは分離したPipelineとして連携を検討する
- [ ] 画像Provider入力、音声入力
- [ ] AIによる査読・正典化支援
- [ ] RAG、自律エージェント、共同作業、同期

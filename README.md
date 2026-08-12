# f-Workbench

人間がMarkdown／プレーンテキストの資料、執筆中の本文、会話履歴、複数のAI Providerを、自分で選択・確認・制御するためのローカル優先Workbenchです。

f-Workbenchは「AIに作品を作らせるチャットアプリ」ではありません。人間が創作・思考・執筆の主導権を持ち、必要な場面だけAIを道具として利用するための作業環境です。

## 何を目指しているか

中心にある原則は次の三つです。

1. AIを使わずに済む処理は機械処理で行う。
2. AIが必要ならLOCALを優先し、REMOTEは価値と送信内容を確認して使う。
3. AIへ何を送り、何が返り、どの履歴を次に使うかを人間が決める。

MarkdownやTXTはアプリ独自形式へ閉じ込めません。AI、UI、技術スタックが将来変わっても、ユーザーの文章は通常のファイルとして残ります。

## 現在できること

### 資料を選び、送信内容を組み立てる

- 一つのローカルフォルダをProjectとして開き、見える `.md`／`.txt` を再帰探索する
- 隠し項目、シンボリックリンク、Projectごとの除外フォルダを探索対象から外す
- 資料を正典／非正典／未審査／没へ分類する
- 今回使う資料だけを選び、順番と参照／ネガティブ用途を決める
- Project System Prompt、参照する過去ターン、Context、User Inputから最終Promptを組み立てる
- 送信資料のファイル名と全文、User Input Diff、最終Prompt全文、Provider／Modelを送信前に確認する
- 明示承認後に内容が変わった場合、古い承認を無効にする
- 承認はProvider通信開始時に一度だけ消費し、不明な通信結果を自動再送しない

### AIと会話し、再現可能な履歴を残す

- 成功した送受信だけをSQLiteのThread／Message Snapshotへ保存する
- 送信時点のContext本文、System Prompt、User Input、Provider、Model、Token使用量を後から確認する
- 過去ターンをThreadへ残したまま、次回Promptで参照する／しないを切り替える
- Thread名変更、ローカル検索、Markdown書き出し、完全削除を行う
- 正典宣言したUser InputをThreadとは別のメモとして残し、後から確認・Context利用する
- AI応答後にローカル保存だけ失敗した場合、応答を見失わず「保存だけ再試行」またはコピーできる

### 一つの画面で執筆とAI応答を往復する

- Project内のMarkdown／TXTを単一Editorで新規作成・編集・検索・手動保存する
- Undo／Redo、行数表示、外部変更検知、検知できた通常の競合時の上書き停止を利用する
- Command Paletteから行移動、行範囲選択、全文選択、冒頭・末尾移動を行う
- Assistant応答の全文または同じ応答内の選択部分をコピーする
- Assistant応答一件をメモリ内の「保持文章」として一時表示・編集する
- 保持文章を本文のカーソル位置または選択範囲へ、一回のUndoで戻せる未保存変更として反映する
- 保持文章を取得元付きMarkdown引用としてUser Inputへ追加し、通常の確認・承認経路でAIへ送る
- 本文／Diff／保持文章の固定三表示を切り替える

未保存のEditor本文や保持文章は、自動的にContextやAIへ送られません。本文への反映も自動保存されず、人間による手動保存が必要です。

### Romajiを執筆と会話に使う

- Romaji User Inputを変更せず、内容へ日本語で返答させる「Romaji会話補助」
- Editorで選択したRomajiだけを、専用AIで日本語候補へ変換する
- 元Romajiと編集可能な日本語候補をDiff表示する
- 文化庁の常用漢字2,136字を機械検査し、範囲外の漢字があれば本文反映を止める
- 変換開始後に元本文が変わった場合、安全のため候補反映を拒否する
- LOCAL Modelを既定とし、REMOTE変換は料金案内を確認した明示操作の後だけ行う

### 画像を確認する

- Project内の `.png`／`.jpg` を一覧表示する
- 元画像を直接書き換えず、現在の容量・寸法・メモリ上限内でローカル縮小プレビューする

画像をAIへ送る機能や画像生成は、現在の実装範囲に含みません。

## 対応Provider

| 区分 | Provider | 現在の送信対象 |
|---|---|---|
| LOCAL | LM Studio | `127.0.0.1:1234` のLOCAL Serverで読み込み済みのLLM |
| REMOTE | OpenAI | GPT-5.6 Luna／Terra／Sol |
| REMOTE | xAI | Grok 4.3 |
| REMOTE | Alibaba Cloud Model Studio | Qwen 3.7 Plus（東京Workspace） |
| REMOTE | Google Gemini | Gemini 3.6 Flash |
| REMOTE | Anthropic Claude | Claude Haiku 4.5の固定Snapshot |

REMOTE Providerは完全一致の許可リストを通したModelだけを送信対象にし、固定EndpointからのHTTP Redirectを追跡しません。Providerの提供状況、契約条件、無料枠、料金は変わる可能性があります。f-Workbenchは料金や無料枠を断定せず、確定情報は各Providerの公式Console／Dashboardで人間が確認する方針です。

OpenAI、xAI、Alibaba Cloud Model Studio、Google Gemini、Anthropic ClaudeのAPIキーは、ProviderごとにmacOS Keychainへ保存します。設定JSONやSQLiteへAPIキー本文を保存しません。

`127.0.0.1` 固定は外部ホストへの誤送信を防ぎますが、そのPortのプロセスがLM Studio本人であることまでは証明しません。LOCAL送信前に、自分でLM Studioを起動していることを確認してください。

## 安全境界

- 資料探索では先にファイル名・パス・サイズを確認し、本文はユーザーが選んだ後だけ読む
- 選択時のProjectルートIdentityをCoreが保持し、通常の差替えを検知した場合は操作を停止する。最後のOS操作直前に同一ユーザーが起こす微小な競合の制約はArchitectureに明記する
- 探索後に増えたContextも現在容量を限定読込みし、選択合計が上限を超えたら送信候補にしない
- 送信候補の組立、承認、Provider送信を別操作にする
- 候補組立中は入力・Context・Provider／Model・Project変更を止め、変更前の非同期結果を後から復活させない
- Provider通信開始後は承認を復活させず、Timeoutやエラーを自動再送しない
- Provider応答後にSQLite保存だけ失敗した場合、Providerへ再送せず同じIDでSnapshot保存だけ再試行する
- 未保存AI応答やProvider結果待ち処理がある間は、通常CloseとmacOSの `Command + Q` を停止する。強制終了、クラッシュ、OS停止、電源断は保護対象外
- LOCALからREMOTEへ自動昇格しない
- Editor本文、保持文章、クリップボード、正典分類を自動でAIへ送らない
- 未知のCommand文字列を実行せず、Core、Provider、OSへ渡さない
- 設定JSONが壊れて読めない場合、勝手に初期化・上書きしない
- 設定、System Prompt、モデルキャッシュ、Editor本文は一時ファイルを完成させてから置き換える
- Snapshot内のJSONが壊れている場合は空扱いせず、破損を明示して読込みを止める
- Tauri WebViewのCSPで、必要なローカル資産・IPC以外の読込み先を制限する
- Thread削除は完全削除として扱うが、正典宣言メモは独立したProject資産として残す

REMOTEへ送った情報の取扱いは各Providerの契約・設定に従います。機密資料や公開前の創作物を送る場合は、最終Prompt全文とProvider側のデータ利用条件を必ず確認してください。

## 対応環境と前提

現在の開発・実機検証対象はmacOSです。Windows対応は将来候補ですが、現在は検証していません。

開発版の起動には次が必要です。

- macOS
- Node.js／npm
- Rust toolchain
- TauriのmacOS向けビルド環境
- LOCAL AIを使う場合のみ、LM Studioと読み込み済みLLM
- REMOTE AIを使う場合のみ、対象ProviderのAPIキーと利用可能な契約

## 開発版を起動する

```bash
git clone https://github.com/zattusann3/f-Workbench_for_Mac_Release.git
cd f-Workbench
npm install
npm run tauri dev
```

現在は一般利用者向けの署名済みインストーラーではなく、ソースから起動する開発版です。詳しい操作は [CHEATSHEET.md](CHEATSHEET.md) を参照してください。

## 保存場所

参照したProjectフォルダへWorkbench設定や会話履歴を書き込みません。macOSでは次へ保存します。

```text
~/Documents/f-Workbench Data/
```

主な内容は次のとおりです。

- `workbench-settings.json`: 前回のProject、探索上限、非秘密のProvider設定
- `ProjectSettings/.../project-settings.json`: 除外フォルダと資料分類
- `ProjectSettings/.../system-prompt.md`: Project System Prompt
- `ProviderCache/`: Provider別Model一覧キャッシュ
- `f-workbench.sqlite3`: Thread、Message Snapshot、正典宣言メモ

ProjectのMarkdown／TXT本文は元のProjectフォルダに残り、Workbench独自データへ複製して管理しません。ただし、AIへ実際に送ったContext本文は再現性のためMessage Snapshotへ保存します。

## 現在行わないこと

- 完全自律エージェント、勝手な複数段階実行、高額Modelへの自動昇格
- 高度なRAG、Context自動選択・自動圧縮、AIによる自動査読
- 共同編集、アカウント、クラウド同期、複数ユーザー利用
- 複数Projectの同時管理、複数ファイルEditorタブ
- LM Studioの自動起動・Model管理、Windows／LAN経由のLOCAL接続
- 画像・音声のAI入力、画像生成、音声応答
- Tokenからの確定料金計算
- 正典宣言メモからProject Markdownへの自動正典化
- 許可リスト外Modelや未対応Providerへの汎用送信

将来構想はありますが、現在の実装と混同しないよう [MULTI_PROVIDER_VISION.md](MULTI_PROVIDER_VISION.md) に分離しています。

## 開発時の確認

```bash
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
```

## 設計資料

読む順番の目安です。

1. [DevelopmentCharter.txt](DevelopmentCharter.txt) — 変えない開発思想
2. [README.md](README.md) — 現在できること
3. [Non_Goals.txt](Non_Goals.txt) — 現在行わないこと
4. [Architecture.md](Architecture.md) — 現在の構造と安全境界
5. [DECISIONS.md](DECISIONS.md) — 採用した設計判断
6. [Glossary.md](Glossary.md) — 用語の意味
7. [TODO.md](TODO.md) — 実装済み確認と今後の候補

[Draft_v0_1.txt](Draft_v0_1.txt) は出発点を記録した歴史的Draftです。現在仕様の正本ではありません。

## ライセンス

このプロジェクトは [MIT License](LICENSE) で公開します。

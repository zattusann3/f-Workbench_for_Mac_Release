Glossary

この文書は、f-Workbenchで使用する用語を定義する。

用語の意味に迷った場合は、この文書を正とする。

⸻

Workbench

AIを制御・活用するためのアプリケーション全体。

Core・UI・Providerなどを含む総称。

⸻

Core

Workbenchの中心となるロジック。

UIやProviderに依存しない。

⸻

Command

Coreへ要求する操作。

GUI・ショートカット・コマンド入力など、すべての操作はCommandへ変換される。

⸻

Command Palette

Commandを直接入力するための入力欄。

プリセット選択機能も兼ねる。

⸻

Pipeline

Command実行時の処理の流れ。

例：

Command
→ Context収集
→ Prompt生成
→ Provider送信
→ 保存

⸻

Provider

AIサービスとの通信を担当する実装。

例：

* OpenAI
* LM Studio
* Ollama
* xAI

⸻

Model

Providerが提供する個々のAIモデル。

例：

* GPT-5.6 Sol
* GPT-5.6 Luna

⸻

Thread

一つの会話単位。

Messageを時系列で保持する。

⸻

Message

Threadを構成する一回分のやり取り。

Prompt・Response・Contextなどを含む。

⸻

Prompt

AIへ送信する入力。

System Prompt・Context・User Inputなどを組み立てた最終入力も含めて扱う。

⸻

System Prompt

AIの振る舞いを定義するプロンプト。

⸻

User Input

ユーザーが直接入力した文章。

⸻

Context

Promptへ追加される補足情報。

主にMarkdownから読み込まれる。

⸻

Project

一つの創作・開発対象。

世界観や設定などのMarkdown群を保持する。

⸻

Workspace

Workbench全体の作業環境。

複数Projectを切り替えられることを想定する。

⸻

Preset

事前に登録された設定。

Commandから呼び出すこともできる。

⸻

Storage

データ保存機能。

SQLiteやJSONなどを担当する。

⸻

Cache

再利用可能な一時データ。

性能向上を目的とする。

⸻

Token

AIサービスへ送信・受信されるトークン。

コスト管理対象。

⸻

Cost

AI利用によって発生する消費量。

トークン数・API料金などを含む。

⸻

Local AI

ローカルPC上で動作するAI。

通信を必要としない。

⸻

Remote AI

ネットワーク越しに利用するAI。

APIを通じて利用する。

⸻

Strategy

ある処理をどの方法で実行するかを決めるルール。

例：

* NONE
* LOCAL
* REMOTE
use std::{
    collections::HashMap,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use rusqlite::{params, types::Type, Connection, OptionalExtension, Transaction};
use serde::Serialize;
use serde_json::Value;
use time::{format_description::well_known::Rfc3339, OffsetDateTime, UtcOffset};

use crate::provider::ConversationTurn;

#[derive(Serialize)]
pub struct ThreadSummary {
    pub id: String,
    pub title: String,
    pub created_at_unix: i64,
    pub updated_at_unix: i64,
    pub message_count: i64,
}

#[derive(Serialize)]
pub struct MessageSnapshot {
    pub id: String,
    pub included_in_context: bool,
    pub created_at_unix: i64,
    pub original_user_input: String,
    pub sent_user_input: String,
    pub canonical_declaration: bool,
    pub system_prompt: String,
    pub prompt_body: String,
    pub final_prompt_preview: String,
    pub contexts: Value,
    pub provider: String,
    pub model_id: String,
    pub provider_response_id: String,
    pub response_text: String,
    pub finish_reason: Option<String>,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub reasoning_tokens: Option<i64>,
    pub total_tokens: Option<i64>,
    pub history_message_ids: Vec<String>,
}

#[derive(Serialize)]
pub struct ThreadDetail {
    pub id: String,
    pub title: String,
    pub created_at_unix: i64,
    pub updated_at_unix: i64,
    pub messages: Vec<MessageSnapshot>,
}

#[derive(Clone, Serialize)]
pub struct CanonicalMemo {
    pub id: String,
    pub user_input: String,
    pub declared_at_unix: i64,
    pub source_thread_id: String,
    pub source_message_id: String,
    pub source_thread_deleted: bool,
}

#[cfg_attr(test, derive(Clone, Copy))]
pub struct SaveExchange<'a> {
    pub project_id: &'a str,
    pub project_root: &'a str,
    pub thread_id: &'a str,
    pub create_thread: bool,
    pub message_id: &'a str,
    pub canonical_memo_id: Option<&'a str>,
    pub created_at_unix: i64,
    pub original_user_input: &'a str,
    pub sent_user_input: &'a str,
    pub canonical_declaration: bool,
    pub system_prompt: &'a str,
    pub prompt_body: &'a str,
    pub final_prompt_preview: &'a str,
    pub contexts_json: &'a str,
    pub history_message_ids_json: &'a str,
    pub provider: &'a str,
    pub model_id: &'a str,
    pub provider_response_id: &'a str,
    pub response_text: &'a str,
    pub finish_reason: Option<&'a str>,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub reasoning_tokens: Option<i64>,
    pub total_tokens: Option<i64>,
}

struct StoredExchange {
    thread_id: String,
    project_id: String,
    project_root: String,
    created_at_unix: i64,
    original_user_input: String,
    sent_user_input: String,
    canonical_declaration: bool,
    system_prompt: String,
    prompt_body: String,
    final_prompt_preview: String,
    contexts_json: String,
    history_message_ids_json: String,
    provider: String,
    model_id: String,
    provider_response_id: String,
    response_text: String,
    finish_reason: Option<String>,
    input_tokens: Option<i64>,
    output_tokens: Option<i64>,
    reasoning_tokens: Option<i64>,
    total_tokens: Option<i64>,
}

struct StoredCanonicalDeclaration {
    id: String,
    project_id: String,
    project_root: Option<String>,
    user_input: String,
    declared_at_unix: i64,
    source_thread_id: String,
    source_message_id: String,
}

pub fn initialize(path: &Path) -> Result<(), String> {
    let connection = open(path)?;
    connection
        .execute_batch(
            "
            CREATE TABLE IF NOT EXISTS threads (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL,
                project_root TEXT NOT NULL,
                title TEXT NOT NULL,
                created_at_unix INTEGER NOT NULL,
                updated_at_unix INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_threads_project_updated
                ON threads(project_id, updated_at_unix DESC);

            CREATE TABLE IF NOT EXISTS messages (
                id TEXT PRIMARY KEY,
                thread_id TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
                created_at_unix INTEGER NOT NULL,
                original_user_input TEXT NOT NULL,
                sent_user_input TEXT NOT NULL,
                canonical_declaration INTEGER NOT NULL,
                system_prompt TEXT NOT NULL,
                prompt_body TEXT NOT NULL,
                final_prompt_preview TEXT NOT NULL,
                contexts_json TEXT NOT NULL,
                provider TEXT NOT NULL,
                model_id TEXT NOT NULL,
                provider_response_id TEXT NOT NULL,
                response_text TEXT NOT NULL,
                finish_reason TEXT,
                input_tokens INTEGER,
                output_tokens INTEGER,
                reasoning_tokens INTEGER,
                total_tokens INTEGER,
                included_in_context INTEGER NOT NULL DEFAULT 1,
                history_message_ids_json TEXT NOT NULL DEFAULT '[]'
            );
            CREATE INDEX IF NOT EXISTS idx_messages_thread_created
                ON messages(thread_id, created_at_unix, id);

            CREATE TABLE IF NOT EXISTS canonical_declarations (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL,
                project_root TEXT,
                user_input TEXT NOT NULL,
                declared_at_unix INTEGER NOT NULL,
                source_thread_id TEXT NOT NULL,
                source_message_id TEXT NOT NULL,
                source_thread_deleted INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_canonical_project_declared
                ON canonical_declarations(project_id, declared_at_unix DESC);
            ",
        )
        .map_err(|_| "履歴データベースを初期化できませんでした".to_string())?;
    ensure_message_column(
        &connection,
        "included_in_context",
        "ALTER TABLE messages ADD COLUMN included_in_context INTEGER NOT NULL DEFAULT 1",
    )?;
    ensure_message_column(
        &connection,
        "history_message_ids_json",
        "ALTER TABLE messages ADD COLUMN history_message_ids_json TEXT NOT NULL DEFAULT '[]'",
    )?;
    ensure_message_column(
        &connection,
        "finish_reason",
        "ALTER TABLE messages ADD COLUMN finish_reason TEXT",
    )?;
    ensure_message_column(
        &connection,
        "reasoning_tokens",
        "ALTER TABLE messages ADD COLUMN reasoning_tokens INTEGER",
    )?;
    ensure_canonical_declaration_column(
        &connection,
        "project_root",
        "ALTER TABLE canonical_declarations ADD COLUMN project_root TEXT",
    )?;
    connection
        .execute(
            "UPDATE canonical_declarations
             SET project_root = (
                 SELECT t.project_root FROM threads t
                 WHERE t.id = canonical_declarations.source_thread_id
                   AND t.project_id = canonical_declarations.project_id
             )
             WHERE project_root IS NULL
               AND EXISTS (
                   SELECT 1 FROM threads t
                   WHERE t.id = canonical_declarations.source_thread_id
                     AND t.project_id = canonical_declarations.project_id
               )",
            [],
        )
        .map_err(|_| "正典宣言メモのProject帰属を更新できませんでした".to_string())?;
    Ok(())
}

pub fn migrate_project_id(
    path: &Path,
    legacy_project_id: &str,
    project_id: &str,
    project_root: &str,
) -> Result<(), String> {
    if legacy_project_id == project_id || !path.exists() {
        return Ok(());
    }
    initialize(path)?;
    let mut connection = open(path)?;
    let transaction = connection
        .transaction()
        .map_err(|_| "Project IDの履歴移行を開始できませんでした".to_string())?;
    let legacy_roots = {
        let mut statement = transaction
            .prepare("SELECT DISTINCT project_root FROM threads WHERE project_id = ?1")
            .map_err(|_| "旧Project IDの履歴を確認できませんでした".to_string())?;
        let rows = statement
            .query_map([legacy_project_id], |row| row.get::<_, String>(0))
            .map_err(|_| "旧Project IDの履歴を確認できませんでした".to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|_| "旧Project IDの履歴を確認できませんでした".to_string())?
    };
    if legacy_roots.iter().any(|root| root != project_root) {
        return Err(
            "旧Project IDに別のProject履歴が混在しています。安全のため自動移行を停止しました"
                .to_string(),
        );
    }
    let destination_roots = {
        let mut statement = transaction
            .prepare("SELECT DISTINCT project_root FROM threads WHERE project_id = ?1")
            .map_err(|_| "移行先Project IDの履歴を確認できませんでした".to_string())?;
        let rows = statement
            .query_map([project_id], |row| row.get::<_, String>(0))
            .map_err(|_| "移行先Project IDの履歴を確認できませんでした".to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|_| "移行先Project IDの履歴を確認できませんでした".to_string())?
    };
    if destination_roots.iter().any(|root| root != project_root) {
        return Err(
            "移行先Project IDに別のProject履歴があります。安全のため自動移行を停止しました"
                .to_string(),
        );
    }
    let unattributed_memos: i64 = transaction
        .query_row(
            "SELECT COUNT(*) FROM canonical_declarations
             WHERE project_id IN (?1, ?2) AND project_root IS NULL",
            params![legacy_project_id, project_id],
            |row| row.get(0),
        )
        .map_err(|_| "旧正典宣言メモのProject帰属を確認できませんでした".to_string())?;
    if unattributed_memos > 0 {
        return Err(
            "旧または移行先の正典宣言メモに元Projectを証明できないデータがあります。別Projectへの混入を避けるため自動移行を停止しました"
                .to_string(),
        );
    }
    let memo_roots = {
        let mut statement = transaction
            .prepare(
                "SELECT DISTINCT project_root FROM canonical_declarations
                 WHERE project_id IN (?1, ?2) AND project_root IS NOT NULL",
            )
            .map_err(|_| "正典宣言メモのProject帰属を確認できませんでした".to_string())?;
        let rows = statement
            .query_map(params![legacy_project_id, project_id], |row| {
                row.get::<_, String>(0)
            })
            .map_err(|_| "正典宣言メモのProject帰属を確認できませんでした".to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|_| "正典宣言メモのProject帰属を確認できませんでした".to_string())?
    };
    if memo_roots.iter().any(|root| root != project_root) {
        return Err(
            "旧または移行先Project IDに別Projectの正典宣言メモがあります。安全のため自動移行を停止しました"
                .to_string(),
        );
    }
    transaction
        .execute(
            "UPDATE canonical_declarations SET project_id = ?1
             WHERE project_id = ?2 AND project_root = ?3",
            params![project_id, legacy_project_id, project_root],
        )
        .map_err(|_| "正典宣言メモのProject IDを移行できませんでした".to_string())?;
    transaction
        .execute(
            "UPDATE threads SET project_id = ?1
             WHERE project_id = ?2 AND project_root = ?3",
            params![project_id, legacy_project_id, project_root],
        )
        .map_err(|_| "ThreadのProject IDを移行できませんでした".to_string())?;
    transaction
        .commit()
        .map_err(|_| "Project IDの履歴移行を確定できませんでした".to_string())
}

pub fn list_threads(path: &Path, project_id: &str) -> Result<Vec<ThreadSummary>, String> {
    search_threads(path, project_id, "")
}

pub fn search_threads(
    path: &Path,
    project_id: &str,
    query: &str,
) -> Result<Vec<ThreadSummary>, String> {
    let query = query.trim();
    if query.chars().count() > 200 {
        return Err("Thread検索は200文字以内にしてください".to_string());
    }
    let connection = open(path)?;
    let mut statement = connection
        .prepare(
            "SELECT t.id, t.title, t.created_at_unix, t.updated_at_unix, COUNT(m.id)
             FROM threads t LEFT JOIN messages m ON m.thread_id = t.id
             WHERE t.project_id = ?1 AND (
                 ?2 = '' OR
                 instr(lower(t.title), lower(?2)) > 0 OR
                 EXISTS (
                     SELECT 1 FROM messages search_message
                     WHERE search_message.thread_id = t.id AND (
                         instr(lower(search_message.original_user_input), lower(?2)) > 0 OR
                         instr(lower(search_message.sent_user_input), lower(?2)) > 0 OR
                         instr(lower(search_message.final_prompt_preview), lower(?2)) > 0 OR
                         instr(lower(search_message.response_text), lower(?2)) > 0
                     )
                 )
             )
             GROUP BY t.id
             ORDER BY t.updated_at_unix DESC, t.id DESC
             LIMIT 200",
        )
        .map_err(|_| "Thread一覧を準備できませんでした".to_string())?;
    let rows = statement
        .query_map(params![project_id, query], |row| {
            Ok(ThreadSummary {
                id: row.get(0)?,
                title: row.get(1)?,
                created_at_unix: row.get(2)?,
                updated_at_unix: row.get(3)?,
                message_count: row.get(4)?,
            })
        })
        .map_err(|_| "Thread一覧を読み込めませんでした".to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|_| "Thread一覧を読み込めませんでした".to_string())
}

pub fn rename_thread(
    path: &Path,
    project_id: &str,
    thread_id: &str,
    title: &str,
) -> Result<ThreadDetail, String> {
    let title = title.trim();
    if title.is_empty() {
        return Err("Thread名を入力してください".to_string());
    }
    if title.chars().count() > 120 {
        return Err("Thread名は120文字以内にしてください".to_string());
    }
    if title
        .chars()
        .any(|character| matches!(character, '\n' | '\r'))
    {
        return Err("Thread名に改行は使えません".to_string());
    }
    let mut connection = open(path)?;
    let transaction = connection
        .transaction()
        .map_err(|_| "Thread名の変更を開始できませんでした".to_string())?;
    validate_thread(&transaction, project_id, thread_id)?;
    transaction
        .execute(
            "UPDATE threads SET title = ?1, updated_at_unix = ?2 WHERE id = ?3",
            params![title, unix_now()?, thread_id],
        )
        .map_err(|_| "Thread名を保存できませんでした".to_string())?;
    transaction
        .commit()
        .map_err(|_| "Thread名の変更を確定できませんでした".to_string())?;
    get_thread(path, project_id, thread_id)
}

pub fn thread_markdown(path: &Path, project_id: &str, thread_id: &str) -> Result<String, String> {
    let thread = get_thread(path, project_id, thread_id)?;
    let turn_numbers: HashMap<_, _> = thread
        .messages
        .iter()
        .enumerate()
        .map(|(index, message)| (message.id.as_str(), index + 1))
        .collect();
    let mut output = format!(
        "# {}\n\n- Thread ID: `{}`\n- 作成日時: `{}`\n- 更新日時: `{}`\n- Messageターン数: `{}`\n\n> f-Workbenchから書き出したローカルSnapshotです。参照しないターンも記録として含みます。\n",
        thread.title,
        thread.id,
        human_time(thread.created_at_unix),
        human_time(thread.updated_at_unix),
        thread.messages.len()
    );
    for (index, message) in thread.messages.iter().enumerate() {
        let referenced_turns = message
            .history_message_ids
            .iter()
            .filter_map(|id| turn_numbers.get(id.as_str()))
            .map(|turn| format!("Turn {turn}"))
            .collect::<Vec<_>>();
        output.push_str(&format!(
            "\n---\n\n## Turn {}\n\n- Message ID: `{}`\n- 送信日時: `{}`\n- 現在の参照設定: **{}**\n- Provider / Model: `{}` / `{}`\n- Provider Response ID: `{}`\n- 終了理由: `{}`\n- この送信で参照した過去ターン: {}\n- Token: input `{}` / output `{}` / reasoning `{}` / total `{}`\n- 正典宣言: **{}**\n\n### 元のUser Input\n\n{}\n\n### 送信Snapshot全文\n\n{}\n\n### Assistant Response\n\n{}\n",
            index + 1,
            message.id,
            human_time(message.created_at_unix),
            if message.included_in_context { "参照する" } else { "参照しない" },
            message.provider,
            message.model_id,
            message.provider_response_id,
            message.finish_reason.as_deref().unwrap_or("不明"),
            if referenced_turns.is_empty() { "なし".to_string() } else { referenced_turns.join(", ") },
            optional_number(message.input_tokens),
            optional_number(message.output_tokens),
            optional_number(message.reasoning_tokens),
            optional_number(message.total_tokens),
            if message.canonical_declaration { "あり" } else { "なし" },
            fenced_block(&message.original_user_input),
            fenced_block(&message.final_prompt_preview),
            fenced_block(&message.response_text),
        ));
    }
    Ok(output)
}

pub fn get_thread(path: &Path, project_id: &str, thread_id: &str) -> Result<ThreadDetail, String> {
    let connection = open(path)?;
    let header = connection
        .query_row(
            "SELECT id, title, created_at_unix, updated_at_unix
             FROM threads WHERE id = ?1 AND project_id = ?2",
            params![thread_id, project_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()
        .map_err(|_| "Threadを読み込めませんでした".to_string())?
        .ok_or_else(|| "このProjectのThreadが見つかりません".to_string())?;

    let mut statement = connection
        .prepare(
            "SELECT id, created_at_unix, original_user_input, sent_user_input,
                    canonical_declaration, system_prompt, prompt_body, final_prompt_preview,
                    contexts_json, provider, model_id, provider_response_id, response_text,
                    finish_reason, input_tokens, output_tokens, reasoning_tokens, total_tokens, included_in_context,
                    history_message_ids_json
             FROM messages WHERE thread_id = ?1 ORDER BY created_at_unix, id",
        )
        .map_err(|_| "Message Snapshotを準備できませんでした".to_string())?;
    let rows = statement
        .query_map([thread_id], |row| {
            let contexts_text: String = row.get(8)?;
            let contexts = serde_json::from_str::<Vec<Value>>(&contexts_text)
                .map(Value::Array)
                .map_err(|error| {
                    rusqlite::Error::FromSqlConversionFailure(8, Type::Text, Box::new(error))
                })?;
            let history_text: String = row.get(19)?;
            let history_message_ids =
                serde_json::from_str::<Vec<String>>(&history_text).map_err(|error| {
                    rusqlite::Error::FromSqlConversionFailure(19, Type::Text, Box::new(error))
                })?;
            Ok(MessageSnapshot {
                id: row.get(0)?,
                included_in_context: row.get::<_, i64>(18)? != 0,
                created_at_unix: row.get(1)?,
                original_user_input: row.get(2)?,
                sent_user_input: row.get(3)?,
                canonical_declaration: row.get::<_, i64>(4)? != 0,
                system_prompt: row.get(5)?,
                prompt_body: row.get(6)?,
                final_prompt_preview: row.get(7)?,
                contexts,
                provider: row.get(9)?,
                model_id: row.get(10)?,
                provider_response_id: row.get(11)?,
                response_text: row.get(12)?,
                finish_reason: row.get(13)?,
                input_tokens: row.get(14)?,
                output_tokens: row.get(15)?,
                reasoning_tokens: row.get(16)?,
                total_tokens: row.get(17)?,
                history_message_ids,
            })
        })
        .map_err(|_| "Message Snapshotを読み込めませんでした".to_string())?;
    let messages = rows.collect::<Result<Vec<_>, _>>().map_err(|_| {
        "Message Snapshotの保存データが壊れているため、空として扱わず読込みを停止しました"
            .to_string()
    })?;
    Ok(ThreadDetail {
        id: header.0,
        title: header.1,
        created_at_unix: header.2,
        updated_at_unix: header.3,
        messages,
    })
}

pub fn conversation_history(
    path: &Path,
    project_id: &str,
    thread_id: Option<&str>,
) -> Result<Vec<ConversationTurn>, String> {
    let Some(thread_id) = thread_id else {
        return Ok(Vec::new());
    };
    let thread = get_thread(path, project_id, thread_id)?;
    Ok(thread
        .messages
        .into_iter()
        .enumerate()
        .filter(|(_, message)| message.included_in_context)
        .map(|(index, message)| ConversationTurn {
            message_id: message.id,
            thread_turn: index + 1,
            prompt_body: message.prompt_body,
            response_text: message.response_text,
        })
        .collect())
}

pub fn save_exchange(path: &Path, exchange: SaveExchange<'_>) -> Result<ThreadDetail, String> {
    let mut connection = open(path)?;
    let transaction = connection
        .transaction()
        .map_err(|_| "送受信Snapshotの保存を開始できませんでした".to_string())?;
    let existing: Option<StoredExchange> = transaction
        .query_row(
            "SELECT t.id, t.project_id, t.project_root,
                    m.created_at_unix, m.original_user_input, m.sent_user_input,
                    m.canonical_declaration, m.system_prompt, m.prompt_body,
                    m.final_prompt_preview, m.contexts_json, m.history_message_ids_json,
                    m.provider, m.model_id, m.provider_response_id, m.response_text,
                    m.finish_reason, m.input_tokens, m.output_tokens, m.reasoning_tokens,
                    m.total_tokens
             FROM messages m JOIN threads t ON t.id = m.thread_id
             WHERE m.id = ?1",
            [exchange.message_id],
            |row| {
                Ok(StoredExchange {
                    thread_id: row.get(0)?,
                    project_id: row.get(1)?,
                    project_root: row.get(2)?,
                    created_at_unix: row.get(3)?,
                    original_user_input: row.get(4)?,
                    sent_user_input: row.get(5)?,
                    canonical_declaration: row.get::<_, i64>(6)? != 0,
                    system_prompt: row.get(7)?,
                    prompt_body: row.get(8)?,
                    final_prompt_preview: row.get(9)?,
                    contexts_json: row.get(10)?,
                    history_message_ids_json: row.get(11)?,
                    provider: row.get(12)?,
                    model_id: row.get(13)?,
                    provider_response_id: row.get(14)?,
                    response_text: row.get(15)?,
                    finish_reason: row.get(16)?,
                    input_tokens: row.get(17)?,
                    output_tokens: row.get(18)?,
                    reasoning_tokens: row.get(19)?,
                    total_tokens: row.get(20)?,
                })
            },
        )
        .optional()
        .map_err(|_| "既存のMessage Snapshotを確認できませんでした".to_string())?;
    if let Some(existing) = existing {
        validate_replayed_exchange(&transaction, &existing, &exchange)?;
        drop(transaction);
        return get_thread(path, exchange.project_id, exchange.thread_id);
    }

    let now = exchange.created_at_unix;
    if exchange.create_thread {
        let existing_thread: Option<(String, String)> = transaction
            .query_row(
                "SELECT project_id, project_root FROM threads WHERE id = ?1",
                [exchange.thread_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|_| "新しいThread IDを確認できませんでした".to_string())?;
        if existing_thread.is_some() {
            return Err("新しいThread IDがすでに使われています".to_string());
        }
        transaction
            .execute(
                "INSERT INTO threads
                 (id, project_id, project_root, title, created_at_unix, updated_at_unix)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
                params![
                    exchange.thread_id,
                    exchange.project_id,
                    exchange.project_root,
                    thread_title(exchange.sent_user_input),
                    now
                ],
            )
            .map_err(|_| "新しいThreadを保存できませんでした".to_string())?;
    } else {
        validate_thread(&transaction, exchange.project_id, exchange.thread_id)?;
        transaction
            .execute(
                "UPDATE threads SET updated_at_unix = ?1 WHERE id = ?2",
                params![now, exchange.thread_id],
            )
            .map_err(|_| "Threadの更新日時を保存できませんでした".to_string())?;
    }
    transaction
        .execute(
            "INSERT INTO messages
             (id, thread_id, created_at_unix, original_user_input, sent_user_input,
              canonical_declaration, system_prompt, prompt_body, final_prompt_preview,
              contexts_json, provider, model_id, provider_response_id, response_text,
              finish_reason, input_tokens, output_tokens, reasoning_tokens, total_tokens, included_in_context,
              history_message_ids_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, 1, ?20)",
            params![
                exchange.message_id,
                exchange.thread_id,
                now,
                exchange.original_user_input,
                exchange.sent_user_input,
                exchange.canonical_declaration,
                exchange.system_prompt,
                exchange.prompt_body,
                exchange.final_prompt_preview,
                exchange.contexts_json,
                exchange.provider,
                exchange.model_id,
                exchange.provider_response_id,
                exchange.response_text,
                exchange.finish_reason,
                exchange.input_tokens,
                exchange.output_tokens,
                exchange.reasoning_tokens,
                exchange.total_tokens,
                exchange.history_message_ids_json
            ],
        )
        .map_err(|_| "Message Snapshotを保存できませんでした".to_string())?;
    if exchange.canonical_declaration {
        let canonical_memo_id = exchange.canonical_memo_id.ok_or_else(|| {
            "正典宣言メモの固定IDがないためSnapshotを保存できませんでした".to_string()
        })?;
        transaction
            .execute(
                "INSERT INTO canonical_declarations
                 (id, project_id, project_root, user_input, declared_at_unix, source_thread_id,
                  source_message_id, source_thread_deleted)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0)",
                params![
                    canonical_memo_id,
                    exchange.project_id,
                    exchange.project_root,
                    exchange.sent_user_input,
                    now,
                    exchange.thread_id,
                    exchange.message_id
                ],
            )
            .map_err(|_| "正典宣言メモを保存できませんでした".to_string())?;
    }
    transaction
        .commit()
        .map_err(|_| "送受信Snapshotを確定できませんでした".to_string())?;
    get_thread(path, exchange.project_id, exchange.thread_id)
}

fn validate_replayed_exchange(
    transaction: &Transaction<'_>,
    existing: &StoredExchange,
    exchange: &SaveExchange<'_>,
) -> Result<(), String> {
    macro_rules! require_same {
        ($field:ident) => {
            if existing.$field != exchange.$field {
                return Err(format!(
                    "Snapshot IDの既存データと再保存内容が一致しません（{}）",
                    stringify!($field)
                ));
            }
        };
    }

    require_same!(thread_id);
    require_same!(project_id);
    require_same!(project_root);
    require_same!(created_at_unix);
    require_same!(original_user_input);
    require_same!(sent_user_input);
    require_same!(canonical_declaration);
    require_same!(system_prompt);
    require_same!(prompt_body);
    require_same!(final_prompt_preview);
    require_same!(contexts_json);
    require_same!(history_message_ids_json);
    require_same!(provider);
    require_same!(model_id);
    require_same!(provider_response_id);
    require_same!(response_text);
    if existing.finish_reason.as_deref() != exchange.finish_reason {
        return Err(
            "Snapshot IDの既存データと再保存内容が一致しません（finish_reason）".to_string(),
        );
    }
    require_same!(input_tokens);
    require_same!(output_tokens);
    require_same!(reasoning_tokens);
    require_same!(total_tokens);

    if exchange.canonical_declaration {
        validate_replayed_canonical_declaration(transaction, exchange)?;
    }
    Ok(())
}

fn validate_replayed_canonical_declaration(
    transaction: &Transaction<'_>,
    exchange: &SaveExchange<'_>,
) -> Result<(), String> {
    let canonical_memo_id = exchange.canonical_memo_id.ok_or_else(|| {
        "正典宣言メモの固定IDがないためSnapshotの再保存内容を確認できませんでした".to_string()
    })?;
    let declarations = {
        let mut statement = transaction
            .prepare(
                "SELECT id, project_id, project_root, user_input, declared_at_unix,
                        source_thread_id, source_message_id
                 FROM canonical_declarations WHERE source_message_id = ?1",
            )
            .map_err(|_| "既存の正典宣言メモを確認できませんでした".to_string())?;
        let rows = statement
            .query_map([exchange.message_id], |row| {
                Ok(StoredCanonicalDeclaration {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    project_root: row.get(2)?,
                    user_input: row.get(3)?,
                    declared_at_unix: row.get(4)?,
                    source_thread_id: row.get(5)?,
                    source_message_id: row.get(6)?,
                })
            })
            .map_err(|_| "既存の正典宣言メモを確認できませんでした".to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|_| "既存の正典宣言メモを確認できませんでした".to_string())?
    };
    if declarations.len() != 1 {
        return Err("Snapshot IDに対応する正典宣言メモが一意に見つかりません".to_string());
    }
    let declaration = &declarations[0];
    let matches = declaration.id == canonical_memo_id
        && declaration.project_id == exchange.project_id
        && declaration.project_root.as_deref() == Some(exchange.project_root)
        && declaration.user_input == exchange.sent_user_input
        && declaration.declared_at_unix == exchange.created_at_unix
        && declaration.source_thread_id == exchange.thread_id
        && declaration.source_message_id == exchange.message_id;
    if !matches {
        return Err("Snapshot IDに対応する正典宣言メモと再保存内容が一致しません".to_string());
    }
    Ok(())
}

pub fn delete_thread(path: &Path, project_id: &str, thread_id: &str) -> Result<(), String> {
    let mut connection = open(path)?;
    let transaction = connection
        .transaction()
        .map_err(|_| "Thread削除を開始できませんでした".to_string())?;
    validate_thread(&transaction, project_id, thread_id)?;
    transaction
        .execute(
            "UPDATE canonical_declarations SET source_thread_deleted = 1
             WHERE project_id = ?1 AND source_thread_id = ?2",
            params![project_id, thread_id],
        )
        .map_err(|_| "正典宣言メモの参照状態を更新できませんでした".to_string())?;
    transaction
        .execute(
            "DELETE FROM threads WHERE id = ?1 AND project_id = ?2",
            params![thread_id, project_id],
        )
        .map_err(|_| "Threadを削除できませんでした".to_string())?;
    transaction
        .commit()
        .map_err(|_| "Thread削除を確定できませんでした".to_string())
}

pub fn set_message_context_inclusion(
    path: &Path,
    project_id: &str,
    thread_id: &str,
    message_id: &str,
    included: bool,
) -> Result<ThreadDetail, String> {
    let mut connection = open(path)?;
    let transaction = connection
        .transaction()
        .map_err(|_| "ターンの参照設定を開始できませんでした".to_string())?;
    validate_thread(&transaction, project_id, thread_id)?;
    let changed = transaction
        .execute(
            "UPDATE messages SET included_in_context = ?1
             WHERE id = ?2 AND thread_id = ?3",
            params![included, message_id, thread_id],
        )
        .map_err(|_| "ターンの参照設定を保存できませんでした".to_string())?;
    if changed != 1 {
        return Err("このThreadのターンが見つかりません".to_string());
    }
    transaction
        .execute(
            "UPDATE threads SET updated_at_unix = ?1 WHERE id = ?2",
            params![unix_now()?, thread_id],
        )
        .map_err(|_| "Threadの更新日時を保存できませんでした".to_string())?;
    transaction
        .commit()
        .map_err(|_| "ターンの参照設定を確定できませんでした".to_string())?;
    get_thread(path, project_id, thread_id)
}

pub fn list_canonical_memos(path: &Path, project_id: &str) -> Result<Vec<CanonicalMemo>, String> {
    let connection = open(path)?;
    let mut statement = connection
        .prepare(
            "SELECT id, user_input, declared_at_unix, source_thread_id,
                    source_message_id, source_thread_deleted
             FROM canonical_declarations WHERE project_id = ?1
             ORDER BY declared_at_unix DESC, id DESC",
        )
        .map_err(|_| "正典宣言メモを準備できませんでした".to_string())?;
    let rows = statement
        .query_map([project_id], |row| {
            Ok(CanonicalMemo {
                id: row.get(0)?,
                user_input: row.get(1)?,
                declared_at_unix: row.get(2)?,
                source_thread_id: row.get(3)?,
                source_message_id: row.get(4)?,
                source_thread_deleted: row.get::<_, i64>(5)? != 0,
            })
        })
        .map_err(|_| "正典宣言メモを読み込めませんでした".to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|_| "正典宣言メモを読み込めませんでした".to_string())
}

pub fn get_canonical_memo(
    path: &Path,
    project_id: &str,
    memo_id: &str,
) -> Result<CanonicalMemo, String> {
    let connection = open(path)?;
    connection
        .query_row(
            "SELECT id, user_input, declared_at_unix, source_thread_id,
                    source_message_id, source_thread_deleted
             FROM canonical_declarations
             WHERE project_id = ?1 AND id = ?2",
            params![project_id, memo_id],
            |row| {
                Ok(CanonicalMemo {
                    id: row.get(0)?,
                    user_input: row.get(1)?,
                    declared_at_unix: row.get(2)?,
                    source_thread_id: row.get(3)?,
                    source_message_id: row.get(4)?,
                    source_thread_deleted: row.get::<_, i64>(5)? != 0,
                })
            },
        )
        .optional()
        .map_err(|_| "正典宣言メモを読み込めませんでした".to_string())?
        .ok_or_else(|| "このProjectの正典宣言メモが見つかりません".to_string())
}

fn open(path: &Path) -> Result<Connection, String> {
    let connection =
        Connection::open(path).map_err(|_| "履歴データベースを開けませんでした".to_string())?;
    connection
        .busy_timeout(Duration::from_secs(5))
        .map_err(|_| "履歴データベースの待機時間を設定できませんでした".to_string())?;
    connection
        .execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")
        .map_err(|_| "履歴データベースの安全設定を有効にできませんでした".to_string())?;
    Ok(connection)
}

fn ensure_message_column(
    connection: &Connection,
    column_name: &str,
    alter_statement: &str,
) -> Result<(), String> {
    let mut statement = connection
        .prepare("PRAGMA table_info(messages)")
        .map_err(|_| "履歴データベースの形式を確認できませんでした".to_string())?;
    let columns = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|_| "履歴データベースの形式を確認できませんでした".to_string())?;
    for column in columns {
        if column.map_err(|_| "履歴データベースの形式を確認できませんでした".to_string())?
            == column_name
        {
            return Ok(());
        }
    }
    connection
        .execute_batch(alter_statement)
        .map_err(|_| "履歴データベースを新しい形式へ更新できませんでした".to_string())
}

fn ensure_canonical_declaration_column(
    connection: &Connection,
    column_name: &str,
    alter_statement: &str,
) -> Result<(), String> {
    let mut statement = connection
        .prepare("PRAGMA table_info(canonical_declarations)")
        .map_err(|_| "正典宣言メモのデータ形式を確認できませんでした".to_string())?;
    let columns = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|_| "正典宣言メモのデータ形式を確認できませんでした".to_string())?;
    for column in columns {
        if column.map_err(|_| "正典宣言メモのデータ形式を確認できませんでした".to_string())?
            == column_name
        {
            return Ok(());
        }
    }
    connection
        .execute_batch(alter_statement)
        .map_err(|_| "正典宣言メモを新しい形式へ更新できませんでした".to_string())
}

fn validate_thread(
    transaction: &Transaction<'_>,
    project_id: &str,
    thread_id: &str,
) -> Result<(), String> {
    let found = transaction
        .query_row(
            "SELECT 1 FROM threads WHERE id = ?1 AND project_id = ?2",
            params![thread_id, project_id],
            |_| Ok(()),
        )
        .optional()
        .map_err(|_| "Threadを確認できませんでした".to_string())?;
    found.ok_or_else(|| "このProjectのThreadが見つかりません".to_string())
}

fn unix_now() -> Result<i64, String> {
    i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| "現在時刻を確認できませんでした".to_string())?
            .as_secs(),
    )
    .map_err(|_| "現在時刻を保存できませんでした".to_string())
}

fn thread_title(user_input: &str) -> String {
    let source = user_input
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("新しいThread");
    let mut title: String = source.chars().take(44).collect();
    if source.chars().count() > 44 {
        title.push('…');
    }
    title
}

fn optional_number(value: Option<i64>) -> String {
    value
        .map(|number| number.to_string())
        .unwrap_or_else(|| "不明".to_string())
}

fn human_time(unix: i64) -> String {
    let offset = UtcOffset::from_hms(9, 0, 0).unwrap_or(UtcOffset::UTC);
    match OffsetDateTime::from_unix_timestamp(unix) {
        Ok(time) => time
            .to_offset(offset)
            .format(&Rfc3339)
            .unwrap_or_else(|_| unix.to_string()),
        Err(_) => unix.to_string(),
    }
}

fn fenced_block(value: &str) -> String {
    let mut longest_run = 0_usize;
    let mut current_run = 0_usize;
    for character in value.chars() {
        if character == '`' {
            current_run += 1;
            longest_run = longest_run.max(current_run);
        } else {
            current_run = 0;
        }
    }
    let fence = "`".repeat(longest_run.saturating_add(1).max(3));
    format!("{fence}\n{value}\n{fence}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary_database() -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "f-workbench-storage-test-{}.sqlite3",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ))
    }

    fn save_fixture(
        path: &Path,
        project_id: &str,
        project_root: &str,
        thread_id: &str,
        message_id: &str,
        canonical: bool,
    ) -> ThreadDetail {
        save_exchange(
            path,
            SaveExchange {
                project_id,
                project_root,
                thread_id,
                create_thread: true,
                message_id,
                canonical_memo_id: canonical.then_some("canonical-fixture"),
                created_at_unix: 1,
                original_user_input: "fixture input",
                sent_user_input: "fixture input",
                canonical_declaration: canonical,
                system_prompt: "",
                prompt_body: "fixture prompt",
                final_prompt_preview: "fixture preview",
                contexts_json: "[]",
                history_message_ids_json: "[]",
                provider: "LM Studio（LOCAL）",
                model_id: "qwen-test",
                provider_response_id: "fixture-response",
                response_text: "fixture response",
                finish_reason: Some("stop"),
                input_tokens: Some(1),
                output_tokens: Some(1),
                reasoning_tokens: Some(0),
                total_tokens: Some(2),
            },
        )
        .expect("save fixture exchange")
    }

    fn idempotence_fixture(canonical: bool) -> SaveExchange<'static> {
        SaveExchange {
            project_id: "project-replay",
            project_root: "/project-replay",
            thread_id: "thread-replay",
            create_thread: true,
            message_id: "message-replay",
            canonical_memo_id: canonical.then_some("canonical-replay"),
            created_at_unix: 123,
            original_user_input: "original replay input",
            sent_user_input: "sent replay input",
            canonical_declaration: canonical,
            system_prompt: "replay system",
            prompt_body: "replay prompt",
            final_prompt_preview: "replay preview",
            contexts_json: "[{\"kind\":\"text\",\"value\":\"context\"}]",
            history_message_ids_json: "[\"prior-message\"]",
            provider: "OpenAI",
            model_id: "gpt-replay",
            provider_response_id: "resp_replay",
            response_text: "replay response",
            finish_reason: Some("completed"),
            input_tokens: Some(10),
            output_tokens: Some(20),
            reasoning_tokens: Some(3),
            total_tokens: Some(30),
        }
    }

    fn save_error(path: &Path, exchange: SaveExchange<'_>, expectation: &str) -> String {
        match save_exchange(path, exchange) {
            Ok(_) => panic!("{expectation}"),
            Err(error) => error,
        }
    }

    #[test]
    fn title_uses_first_non_empty_line_and_is_bounded() {
        assert_eq!(thread_title("\n  hello\nworld"), "hello");
        assert!(thread_title(&"a".repeat(80)).ends_with('…'));
    }

    #[test]
    fn successful_exchange_is_replayable_and_canonical_memo_survives_thread_delete() {
        let path = temporary_database();
        initialize(&path).expect("initialize database");
        let thread = save_exchange(
            &path,
            SaveExchange {
                project_id: "project-a",
                project_root: "/project-a",
                thread_id: "thread-fixed",
                create_thread: true,
                message_id: "message-fixed",
                canonical_memo_id: Some("canonical-fixed"),
                created_at_unix: 1,
                original_user_input: "new canon",
                sent_user_input: "new canon",
                canonical_declaration: true,
                system_prompt: "system",
                prompt_body: "prompt",
                final_prompt_preview: "preview",
                contexts_json: "[]",
                history_message_ids_json: "[]",
                provider: "OpenAI",
                model_id: "gpt-5.6-luna",
                provider_response_id: "resp_1",
                response_text: "response",
                finish_reason: Some("completed"),
                input_tokens: Some(10),
                output_tokens: Some(20),
                reasoning_tokens: Some(2),
                total_tokens: Some(30),
            },
        )
        .expect("save exchange");

        assert_eq!(thread.messages.len(), 1);
        let retried = save_exchange(
            &path,
            SaveExchange {
                project_id: "project-a",
                project_root: "/project-a",
                thread_id: "thread-fixed",
                create_thread: true,
                message_id: "message-fixed",
                canonical_memo_id: Some("canonical-fixed"),
                created_at_unix: 1,
                original_user_input: "new canon",
                sent_user_input: "new canon",
                canonical_declaration: true,
                system_prompt: "system",
                prompt_body: "prompt",
                final_prompt_preview: "preview",
                contexts_json: "[]",
                history_message_ids_json: "[]",
                provider: "OpenAI",
                model_id: "gpt-5.6-luna",
                provider_response_id: "resp_1",
                response_text: "response",
                finish_reason: Some("completed"),
                input_tokens: Some(10),
                output_tokens: Some(20),
                reasoning_tokens: Some(2),
                total_tokens: Some(30),
            },
        )
        .expect("retry idempotent exchange save");
        assert_eq!(retried.messages.len(), 1);
        assert_eq!(
            list_canonical_memos(&path, "project-a")
                .expect("list idempotent canonical memos")
                .len(),
            1
        );
        let history = conversation_history(&path, "project-a", Some(&thread.id))
            .expect("load conversation history");
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].prompt_body, "prompt");
        assert_eq!(history[0].response_text, "response");

        let toggled = set_message_context_inclusion(
            &path,
            "project-a",
            &thread.id,
            &thread.messages[0].id,
            false,
        )
        .expect("exclude turn from future context");
        assert!(!toggled.messages[0].included_in_context);
        assert!(conversation_history(&path, "project-a", Some(&thread.id))
            .expect("load filtered history")
            .is_empty());

        let renamed =
            rename_thread(&path, "project-a", &thread.id, "Renamed Thread").expect("rename thread");
        assert_eq!(renamed.title, "Renamed Thread");
        assert_eq!(
            search_threads(&path, "project-a", "renamed")
                .expect("search title")
                .len(),
            1
        );
        assert_eq!(
            search_threads(&path, "project-a", "response")
                .expect("search response")
                .len(),
            1
        );
        assert!(search_threads(&path, "project-a", "missing")
            .expect("search missing")
            .is_empty());
        let markdown =
            thread_markdown(&path, "project-a", &thread.id).expect("build markdown export");
        assert!(markdown.contains("# Renamed Thread"));
        assert!(markdown.contains("現在の参照設定: **参照しない**"));
        assert!(markdown.contains("### Assistant Response"));

        let memos = list_canonical_memos(&path, "project-a").expect("list memos before delete");
        let memo =
            get_canonical_memo(&path, "project-a", &memos[0].id).expect("get memo in its project");
        assert_eq!(memo.user_input, "new canon");
        assert!(!memo.source_thread_deleted);
        assert!(get_canonical_memo(&path, "project-b", &memo.id).is_err());

        delete_thread(&path, "project-a", &thread.id).expect("delete thread");
        assert!(list_threads(&path, "project-a")
            .expect("list threads")
            .is_empty());
        let memo = get_canonical_memo(&path, "project-a", &memo.id)
            .expect("memo survives source thread deletion");
        assert!(memo.source_thread_deleted);

        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
        let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
    }

    #[test]
    fn replay_rejects_every_changed_snapshot_payload_field() {
        let path = temporary_database();
        initialize(&path).expect("initialize database");
        let original = idempotence_fixture(false);
        save_exchange(&path, original).expect("save original exchange");

        let mismatches = [
            (
                "project_root",
                SaveExchange {
                    project_root: "/different-project-root",
                    ..original
                },
            ),
            (
                "created_at_unix",
                SaveExchange {
                    created_at_unix: 124,
                    ..original
                },
            ),
            (
                "original_user_input",
                SaveExchange {
                    original_user_input: "different original input",
                    ..original
                },
            ),
            (
                "sent_user_input",
                SaveExchange {
                    sent_user_input: "different sent input",
                    ..original
                },
            ),
            (
                "canonical_declaration",
                SaveExchange {
                    canonical_declaration: true,
                    canonical_memo_id: Some("different-canonical"),
                    ..original
                },
            ),
            (
                "system_prompt",
                SaveExchange {
                    system_prompt: "different system",
                    ..original
                },
            ),
            (
                "prompt_body",
                SaveExchange {
                    prompt_body: "different prompt",
                    ..original
                },
            ),
            (
                "final_prompt_preview",
                SaveExchange {
                    final_prompt_preview: "different preview",
                    ..original
                },
            ),
            (
                "contexts_json",
                SaveExchange {
                    contexts_json: "[ {\"kind\":\"text\",\"value\":\"context\"} ]",
                    ..original
                },
            ),
            (
                "history_message_ids_json",
                SaveExchange {
                    history_message_ids_json: "[]",
                    ..original
                },
            ),
            (
                "provider",
                SaveExchange {
                    provider: "different provider",
                    ..original
                },
            ),
            (
                "model_id",
                SaveExchange {
                    model_id: "different model",
                    ..original
                },
            ),
            (
                "provider_response_id",
                SaveExchange {
                    provider_response_id: "different-response-id",
                    ..original
                },
            ),
            (
                "response_text",
                SaveExchange {
                    response_text: "different response",
                    ..original
                },
            ),
            (
                "finish_reason",
                SaveExchange {
                    finish_reason: None,
                    ..original
                },
            ),
            (
                "input_tokens",
                SaveExchange {
                    input_tokens: None,
                    ..original
                },
            ),
            (
                "output_tokens",
                SaveExchange {
                    output_tokens: None,
                    ..original
                },
            ),
            (
                "reasoning_tokens",
                SaveExchange {
                    reasoning_tokens: None,
                    ..original
                },
            ),
            (
                "total_tokens",
                SaveExchange {
                    total_tokens: None,
                    ..original
                },
            ),
        ];

        for (field, changed) in mismatches {
            let error = save_error(&path, changed, field);
            assert!(error.contains(field), "unexpected {field} error: {error}");
        }
        let thread = get_thread(&path, original.project_id, original.thread_id)
            .expect("original snapshot remains readable");
        assert_eq!(thread.messages.len(), 1);
        assert_eq!(thread.messages[0].response_text, original.response_text);

        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
        let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
    }

    #[test]
    fn canonical_replay_requires_the_same_intact_declaration() {
        let path = temporary_database();
        initialize(&path).expect("initialize database");
        let original = idempotence_fixture(true);
        save_exchange(&path, original).expect("save original canonical exchange");
        save_exchange(&path, original).expect("accept exact canonical retry");

        let different_id = SaveExchange {
            canonical_memo_id: Some("different-canonical-id"),
            ..original
        };
        assert!(
            save_error(&path, different_id, "reject different canonical id")
                .contains("正典宣言メモ")
        );

        let corruptions = [
            (
                "UPDATE canonical_declarations SET user_input = 'tampered' WHERE id = 'canonical-replay'",
                "UPDATE canonical_declarations SET user_input = 'sent replay input' WHERE id = 'canonical-replay'",
            ),
            (
                "UPDATE canonical_declarations SET project_root = '/tampered' WHERE id = 'canonical-replay'",
                "UPDATE canonical_declarations SET project_root = '/project-replay' WHERE id = 'canonical-replay'",
            ),
            (
                "UPDATE canonical_declarations SET source_thread_id = 'tampered-thread' WHERE id = 'canonical-replay'",
                "UPDATE canonical_declarations SET source_thread_id = 'thread-replay' WHERE id = 'canonical-replay'",
            ),
            (
                "UPDATE canonical_declarations SET source_message_id = 'tampered-message' WHERE id = 'canonical-replay'",
                "UPDATE canonical_declarations SET source_message_id = 'message-replay' WHERE id = 'canonical-replay'",
            ),
        ];
        for (corrupt, restore) in corruptions {
            let connection = open(&path).expect("open canonical database");
            connection
                .execute(corrupt, [])
                .expect("corrupt canonical declaration");
            drop(connection);
            assert!(
                save_error(&path, original, "reject corrupt canonical declaration")
                    .contains("正典宣言メモ")
            );
            let connection = open(&path).expect("reopen canonical database");
            connection
                .execute(restore, [])
                .expect("restore canonical declaration");
        }
        save_exchange(&path, original).expect("accept retry after declaration restore");

        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
        let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
    }

    #[test]
    fn existing_mvp_database_is_migrated_with_all_turns_included() {
        let path = temporary_database();
        let connection = Connection::open(&path).expect("open old database");
        connection
            .execute_batch(
                "
                PRAGMA foreign_keys = ON;
                CREATE TABLE threads (
                    id TEXT PRIMARY KEY, project_id TEXT NOT NULL, project_root TEXT NOT NULL,
                    title TEXT NOT NULL, created_at_unix INTEGER NOT NULL,
                    updated_at_unix INTEGER NOT NULL
                );
                CREATE TABLE messages (
                    id TEXT PRIMARY KEY,
                    thread_id TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
                    created_at_unix INTEGER NOT NULL,
                    original_user_input TEXT NOT NULL,
                    sent_user_input TEXT NOT NULL,
                    canonical_declaration INTEGER NOT NULL,
                    system_prompt TEXT NOT NULL,
                    prompt_body TEXT NOT NULL,
                    final_prompt_preview TEXT NOT NULL,
                    contexts_json TEXT NOT NULL,
                    provider TEXT NOT NULL,
                    model_id TEXT NOT NULL,
                    provider_response_id TEXT NOT NULL,
                    response_text TEXT NOT NULL,
                    input_tokens INTEGER,
                    output_tokens INTEGER,
                    total_tokens INTEGER
                );
                INSERT INTO threads VALUES ('thread-old', 'project-old', '/old', 'Old', 1, 1);
                INSERT INTO messages VALUES (
                    'message-old', 'thread-old', 1, 'input', 'input', 0, '', 'prompt',
                    'preview', '[]', 'OpenAI', 'gpt-5.6-luna', 'resp-old', 'response',
                    1, 1, 2
                );
                ",
            )
            .expect("create old schema");
        drop(connection);

        initialize(&path).expect("migrate database");
        let thread = get_thread(&path, "project-old", "thread-old").expect("read migrated thread");
        assert!(thread.messages[0].included_in_context);
        assert!(thread.messages[0].history_message_ids.is_empty());
        assert_eq!(thread.messages[0].reasoning_tokens, None);
        assert_eq!(thread.messages[0].finish_reason, None);

        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
        let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
    }

    #[test]
    fn corrupt_snapshot_json_is_never_silently_treated_as_empty() {
        let path = temporary_database();
        initialize(&path).expect("initialize database");
        save_fixture(
            &path,
            "project-corrupt",
            "/project-corrupt",
            "thread-corrupt",
            "message-corrupt",
            false,
        );
        let connection = Connection::open(&path).expect("open fixture database");

        connection
            .execute(
                "UPDATE messages SET contexts_json = '{' WHERE id = 'message-corrupt'",
                [],
            )
            .expect("corrupt contexts json");
        assert!(get_thread(&path, "project-corrupt", "thread-corrupt").is_err());
        assert!(conversation_history(&path, "project-corrupt", Some("thread-corrupt")).is_err());
        assert!(thread_markdown(&path, "project-corrupt", "thread-corrupt").is_err());

        connection
            .execute(
                "UPDATE messages SET contexts_json = '[]', history_message_ids_json = '{}' WHERE id = 'message-corrupt'",
                [],
            )
            .expect("corrupt history shape");
        assert!(get_thread(&path, "project-corrupt", "thread-corrupt").is_err());

        connection
            .execute(
                "UPDATE messages SET contexts_json = '{}', history_message_ids_json = '[]' WHERE id = 'message-corrupt'",
                [],
            )
            .expect("corrupt context shape");
        assert!(get_thread(&path, "project-corrupt", "thread-corrupt").is_err());

        drop(connection);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
        let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
    }

    #[test]
    fn project_id_migration_is_idempotent_and_keeps_threads_and_memos() {
        let path = temporary_database();
        initialize(&path).expect("initialize database");
        save_fixture(
            &path,
            "legacy-id",
            "/project-a",
            "thread-migrate",
            "message-migrate",
            true,
        );

        migrate_project_id(&path, "legacy-id", "expanded-id", "/project-a")
            .expect("migrate project id");
        migrate_project_id(&path, "legacy-id", "expanded-id", "/project-a")
            .expect("repeat migration safely");

        assert!(list_threads(&path, "legacy-id")
            .expect("list legacy threads")
            .is_empty());
        assert_eq!(
            list_threads(&path, "expanded-id")
                .expect("list migrated threads")
                .len(),
            1
        );
        assert_eq!(
            list_canonical_memos(&path, "expanded-id")
                .expect("list migrated memos")
                .len(),
            1
        );

        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
        let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
    }

    #[test]
    fn project_id_migration_refuses_mixed_project_roots_without_changes() {
        let path = temporary_database();
        initialize(&path).expect("initialize database");
        save_fixture(
            &path,
            "legacy-collision",
            "/project-a",
            "thread-a",
            "message-a",
            false,
        );
        save_fixture(
            &path,
            "legacy-collision",
            "/project-b",
            "thread-b",
            "message-b",
            false,
        );

        assert!(migrate_project_id(&path, "legacy-collision", "expanded-a", "/project-a").is_err());
        assert_eq!(
            list_threads(&path, "legacy-collision")
                .expect("legacy rows remain")
                .len(),
            2
        );
        assert!(list_threads(&path, "expanded-a")
            .expect("new id remains empty")
            .is_empty());

        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
        let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
    }

    #[test]
    fn project_id_migration_refuses_unattributed_legacy_canonical_memos() {
        let path = temporary_database();
        initialize(&path).expect("initialize database");
        let connection = open(&path).expect("open database");
        connection
            .execute(
                "INSERT INTO canonical_declarations
                 (id, project_id, project_root, user_input, declared_at_unix,
                  source_thread_id, source_message_id, source_thread_deleted)
                 VALUES ('orphan-memo', 'legacy-orphan', NULL, 'canon', 1,
                         'deleted-thread', 'deleted-message', 1)",
                [],
            )
            .expect("insert unattributed legacy memo");
        drop(connection);

        assert!(
            migrate_project_id(&path, "legacy-orphan", "expanded-orphan", "/project-a").is_err()
        );
        assert_eq!(
            list_canonical_memos(&path, "legacy-orphan")
                .expect("legacy memo remains")
                .len(),
            1
        );
        assert!(list_canonical_memos(&path, "expanded-orphan")
            .expect("destination stays empty")
            .is_empty());

        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
        let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
    }

    #[test]
    fn markdown_fence_grows_past_fences_in_snapshot_text() {
        let block = fenced_block("before ``` inside ```` after");
        assert!(block.starts_with("`````\n"));
        assert!(block.ends_with("\n`````"));
    }
}

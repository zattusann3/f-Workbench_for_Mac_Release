export type EditorLineCommand =
  | { kind: "go_to_line"; line: number }
  | { kind: "select_line_range"; startLine: number; endLine: number }
  | { kind: "select_all" }
  | { kind: "go_to_start" }
  | { kind: "go_to_end" };

export interface EditorLineCommandRequest {
  sequence: number;
  command: EditorLineCommand;
}

export type EditorLineCommandParseResult =
  | { status: "not_line_command" }
  | { status: "invalid"; message: string }
  | {
    status: "valid";
    command: EditorLineCommand;
    label: string;
    description: string;
  };

export const EDITOR_LINE_COMMAND_EXAMPLES = ["L120", "L1~10", "LALL", "LTOP", "LEND"] as const;

function looksLikeEditorLineCommand(value: string) {
  return value === "L"
    || /^L\d/.test(value)
    || /^L(?:ALL|TOP|END)/.test(value);
}

type ParsedLineNumber =
  | { valid: true; number: number }
  | { valid: false; error: string };

function parsePositiveLineNumber(value: string): ParsedLineNumber {
  if (value === "0") return { valid: false, error: "行番号は1から始まります。0行目は指定できません。" };
  if (!/^[1-9]\d*$/.test(value)) {
    return { valid: false, error: "行番号は先頭ゼロや空白を含まない半角の正の整数で入力してください。" };
  }
  const number = Number(value);
  if (!Number.isSafeInteger(number)) {
    return { valid: false, error: "行番号が大きすぎるため安全に扱えません。" };
  }
  return { valid: true, number };
}

function editorRequired(lineCount: number | null) {
  return lineCount === null
    ? { status: "invalid", message: "先にEditorで .md または .txt を開いてください。" } as const
    : null;
}

export function parseEditorLineCommand(
  query: string,
  lineCount: number | null,
): EditorLineCommandParseResult {
  const value = query.trim().toUpperCase();
  if (!value || !looksLikeEditorLineCommand(value)) return { status: "not_line_command" };

  if (value === "LALL") {
    return editorRequired(lineCount) ?? {
      status: "valid",
      command: { kind: "select_all" },
      label: "全文を選択",
      description: `現在の全${lineCount}行を選択します。本文変更や保存は行いません。`,
    };
  }
  if (value === "LTOP") {
    return editorRequired(lineCount) ?? {
      status: "valid",
      command: { kind: "go_to_start" },
      label: "文書冒頭へ移動",
      description: "現在の文書の先頭へカーソルを移動します。",
    };
  }
  if (value === "LEND") {
    return editorRequired(lineCount) ?? {
      status: "valid",
      command: { kind: "go_to_end" },
      label: "文書末尾へ移動",
      description: "現在の文書の末尾へカーソルを移動します。",
    };
  }

  const rangeMatch = /^L(\d+)~(\d+)$/.exec(value);
  if (rangeMatch) {
    const start = parsePositiveLineNumber(rangeMatch[1] ?? "");
    if (!start.valid) return { status: "invalid", message: start.error };
    const end = parsePositiveLineNumber(rangeMatch[2] ?? "");
    if (!end.valid) return { status: "invalid", message: end.error };
    if (start.number > end.number) {
      return { status: "invalid", message: "範囲は開始行を終了行以下にしてください。逆順は実行しません。" };
    }
    if (lineCount === null) {
      return { status: "invalid", message: "先にEditorで .md または .txt を開いてください。" };
    }
    const currentLineCount = lineCount;
    if (end.number > currentLineCount) {
      return { status: "invalid", message: `現在の文書は全${currentLineCount}行です。範囲を文書内に収めてください。` };
    }
    return {
      status: "valid",
      command: { kind: "select_line_range", startLine: start.number, endLine: end.number },
      label: `${start.number}〜${end.number}行目を選択`,
      description: "指定した両端の行本文を含めて選択します。本文変更や保存は行いません。",
    };
  }

  const lineMatch = /^L(\d+)$/.exec(value);
  if (lineMatch) {
    const line = parsePositiveLineNumber(lineMatch[1] ?? "");
    if (!line.valid) return { status: "invalid", message: line.error };
    if (lineCount === null) {
      return { status: "invalid", message: "先にEditorで .md または .txt を開いてください。" };
    }
    const currentLineCount = lineCount;
    if (line.number > currentLineCount) {
      return { status: "invalid", message: `現在の文書は全${currentLineCount}行です。1〜${currentLineCount}を指定してください。` };
    }
    return {
      status: "valid",
      command: { kind: "go_to_line", line: line.number },
      label: `${line.number}行目へ移動`,
      description: "指定行の先頭へカーソルを移動します。",
    };
  }

  return {
    status: "invalid",
    message: "行Commandの形式が不正です。L120、L1~10、LALL、LTOP、LENDのいずれかを入力してください。",
  };
}

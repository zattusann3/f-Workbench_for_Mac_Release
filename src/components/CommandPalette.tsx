import {
  Command as CommandIcon,
  CornerDownLeft,
  Search,
  ShieldCheck,
  X,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";

import {
  EDITOR_LINE_COMMAND_EXAMPLES,
  parseEditorLineCommand,
  type EditorLineCommand,
} from "../lib/editorLineCommands";
import { Badge } from "./ui/badge";
import { Button } from "./ui/button";

export interface ReservedCommand {
  id: `\\${string}`;
  label: string;
  description: string;
  keywords?: string[];
  disabled?: boolean;
  disabledReason?: string;
  run: () => void | Promise<void>;
}

interface CommandPaletteProps {
  commands: ReservedCommand[];
  editorLineCount: number | null;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onEditorLineCommand: (command: EditorLineCommand) => void;
}

function normalized(value: string) {
  return value.trim().toLocaleLowerCase();
}

export function filterReservedCommands(commands: ReservedCommand[], query: string) {
  const target = normalized(query);
  if (!target) return commands;
  return commands.filter((command) =>
    [command.id, command.label, command.description, ...(command.keywords ?? [])]
      .join(" ")
      .toLocaleLowerCase()
      .includes(target),
  );
}

export function CommandPalette({
  commands,
  editorLineCount,
  open,
  onOpenChange,
  onEditorLineCommand,
}: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [activeIndex, setActiveIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);
  const lineCommandResult = useMemo(
    () => parseEditorLineCommand(query, editorLineCount),
    [editorLineCount, query],
  );
  const visibleCommands = useMemo(
    () => lineCommandResult.status === "not_line_command"
      ? filterReservedCommands(commands, query)
      : [],
    [commands, lineCommandResult.status, query],
  );

  useEffect(() => {
    function handleShortcut(event: globalThis.KeyboardEvent) {
      if ((event.metaKey || event.ctrlKey) && event.key.toLocaleLowerCase() === "k") {
        event.preventDefault();
        onOpenChange(!open);
      } else if (open && event.key === "Escape") {
        event.preventDefault();
        onOpenChange(false);
      }
    }
    window.addEventListener("keydown", handleShortcut);
    return () => window.removeEventListener("keydown", handleShortcut);
  }, [onOpenChange, open]);

  useEffect(() => {
    if (open) {
      previousFocusRef.current = document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
      setQuery("");
      setActiveIndex(0);
      window.requestAnimationFrame(() => inputRef.current?.focus());
      return;
    }
    previousFocusRef.current?.focus({ preventScroll: true });
  }, [open]);

  useEffect(() => {
    const firstEnabled = visibleCommands.findIndex((command) => !command.disabled);
    setActiveIndex(firstEnabled >= 0 ? firstEnabled : 0);
  }, [query, visibleCommands.length]);

  function execute(command: ReservedCommand) {
    if (command.disabled) return;
    onOpenChange(false);
    window.requestAnimationFrame(() => void command.run());
  }

  function executeEditorLineCommand() {
    if (lineCommandResult.status !== "valid") return;
    const command = lineCommandResult.command;
    onOpenChange(false);
    window.requestAnimationFrame(() => onEditorLineCommand(command));
  }

  function moveSelection(direction: -1 | 1) {
    if (visibleCommands.length === 0) return;
    let next = activeIndex;
    for (let attempts = 0; attempts < visibleCommands.length; attempts += 1) {
      next = (next + direction + visibleCommands.length) % visibleCommands.length;
      if (!visibleCommands[next]?.disabled) {
        setActiveIndex(next);
        return;
      }
    }
  }

  function handleInputKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (event.nativeEvent.isComposing) return;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      moveSelection(1);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      moveSelection(-1);
    } else if (event.key === "Enter") {
      event.preventDefault();
      if (lineCommandResult.status === "valid") {
        executeEditorLineCommand();
        return;
      }
      const command = visibleCommands[activeIndex];
      if (command) execute(command);
    }
  }

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center bg-stone-950/30 px-4 pt-[10vh] backdrop-blur-sm"
      role="presentation"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onOpenChange(false);
      }}
    >
      <section
        aria-label="Command Palette"
        aria-modal="true"
        className="w-full max-w-2xl overflow-hidden rounded-3xl border border-stone-200 bg-white shadow-2xl"
        role="dialog"
      >
        <div className="flex items-center gap-3 border-b border-stone-200 px-4 py-3">
          <Search className="shrink-0 text-moss" size={19} />
          <input
            ref={inputRef}
            aria-activedescendant={lineCommandResult.status === "valid"
              ? "editor-line-command"
              : visibleCommands[activeIndex]
                ? `command-${activeIndex}`
                : undefined}
            aria-controls="reserved-command-list"
            aria-expanded="true"
            aria-label="予約Commandを検索"
            autoComplete="off"
            className="min-w-0 flex-1 bg-transparent py-1 text-base outline-none placeholder:text-stone-400"
            placeholder="予約Command、L120、L1~10などを入力"
            role="combobox"
            spellCheck={false}
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            onKeyDown={handleInputKeyDown}
          />
          <Badge className="hidden shrink-0 sm:inline-flex">⌘ K</Badge>
          <Button variant="quiet" size="icon" aria-label="Command Paletteを閉じる" onClick={() => onOpenChange(false)}>
            <X size={16} />
          </Button>
        </div>

        <div className="flex items-start gap-2 border-b border-stone-100 bg-[#f8faf8] px-4 py-3 text-xs leading-5 text-stone-600">
          <ShieldCheck className="mt-0.5 shrink-0 text-moss" size={15} />
          <p>登録済み操作と、検証済みのEditor行操作だけを実行します。未知の文字列はCore・Provider・OSへ渡しません。</p>
        </div>

        <div id="reserved-command-list" className="max-h-[52vh] overflow-y-auto p-2" role="listbox">
          {lineCommandResult.status === "valid" ? (
            <button
              id="editor-line-command"
              aria-selected="true"
              className="flex w-full items-center gap-3 rounded-2xl bg-[#eaf2ed] px-4 py-3 text-left transition"
              role="option"
              type="button"
              onClick={executeEditorLineCommand}
            >
              <div className="grid h-9 w-9 shrink-0 place-items-center rounded-xl bg-white text-moss shadow-sm">
                <CommandIcon size={16} />
              </div>
              <div className="min-w-0 flex-1">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="text-sm font-semibold">{lineCommandResult.label}</span>
                  <code className="rounded-md bg-white/80 px-1.5 py-0.5 text-[11px] text-moss">{query.trim().toUpperCase()}</code>
                  <Badge className="bg-white/80 text-moss">Editor内だけ</Badge>
                </div>
                <p className="mt-0.5 text-xs leading-5 text-stone-500">{lineCommandResult.description}</p>
              </div>
              <CornerDownLeft className="shrink-0 text-stone-400" size={15} />
            </button>
          ) : lineCommandResult.status === "invalid" ? (
            <div className="px-5 py-8 text-center">
              <ShieldCheck className="mx-auto text-amber-500" size={30} />
              <p className="mt-3 text-sm font-medium">この行Commandは実行しません</p>
              <p className="mt-1 text-xs leading-5 text-stone-500">{lineCommandResult.message}</p>
              <p className="mt-3 text-[11px] text-stone-400">{EDITOR_LINE_COMMAND_EXAMPLES.join(" · ")}</p>
            </div>
          ) : visibleCommands.length === 0 ? (
            <div className="px-5 py-10 text-center">
              <CommandIcon className="mx-auto text-stone-300" size={30} />
              <p className="mt-3 text-sm font-medium">予約Commandに一致しません</p>
              <p className="mt-1 text-xs leading-5 text-stone-500">この文字列は実行されず、外部にも送られません。</p>
            </div>
          ) : visibleCommands.map((command, index) => (
            <button
              id={`command-${index}`}
              key={command.id}
              aria-disabled={command.disabled}
              aria-selected={index === activeIndex}
              className={`flex w-full items-center gap-3 rounded-2xl px-4 py-3 text-left transition ${command.disabled ? "cursor-not-allowed opacity-45" : index === activeIndex ? "bg-[#eaf2ed]" : "hover:bg-stone-50"}`}
              role="option"
              type="button"
              onClick={() => execute(command)}
              onMouseMove={() => !command.disabled && setActiveIndex(index)}
            >
              <div className="grid h-9 w-9 shrink-0 place-items-center rounded-xl bg-white text-moss shadow-sm">
                <CommandIcon size={16} />
              </div>
              <div className="min-w-0 flex-1">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="text-sm font-semibold">{command.label}</span>
                  <code className="rounded-md bg-white/80 px-1.5 py-0.5 text-[11px] text-moss">{command.id}</code>
                </div>
                <p className="mt-0.5 text-xs leading-5 text-stone-500">{command.disabled ? command.disabledReason ?? command.description : command.description}</p>
              </div>
              {!command.disabled && index === activeIndex && <CornerDownLeft className="shrink-0 text-stone-400" size={15} />}
            </button>
          ))}
        </div>

        <div className="flex flex-wrap items-center gap-x-4 gap-y-1 border-t border-stone-100 bg-stone-50 px-4 py-2.5 text-[11px] text-stone-500">
          <span>↑↓ 選択</span><span>Enter 実行</span><span>Esc 閉じる</span><span>行操作はEditor内だけ</span>
        </div>
      </section>
    </div>
  );
}

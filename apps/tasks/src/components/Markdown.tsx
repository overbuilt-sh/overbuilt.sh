import {
  BoldIcon,
  CodeIcon,
  EyeIcon,
  HeadingIcon,
  ItalicIcon,
  LinkIcon,
  ListChecksIcon,
  ListIcon,
  ListOrderedIcon,
  PencilIcon,
  QuoteIcon,
  SquareCodeIcon,
  StrikethroughIcon,
  cx,
} from "@overbuilt/ui";
import { useLayoutEffect, useMemo, useRef, useState, type ClipboardEvent, type FocusEvent, type KeyboardEvent, type ReactNode } from "react";
import { renderMarkdown } from "../lib/markdown";
import {
  codeBlock,
  continueBlock,
  indentList,
  insertLink,
  pasteLink,
  toggleBlock,
  toggleInline,
  type BlockStyle,
  type Edit,
  type InlineStyle,
  type Selection,
} from "../lib/markdown-edit";

/** Rendered, sanitized Markdown. */
export function Markdown({ source, className }: { source: string; className?: string }) {
  const html = useMemo(() => renderMarkdown(source), [source]);
  return <div className={cx("tk-md", className)} dangerouslySetInnerHTML={{ __html: html }} />;
}

const MAC = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform);
const MOD = MAC ? "⌘" : "Ctrl+";
const SHIFT = MAC ? "⇧" : "Shift+";

type Command = (text: string, sel: Selection) => Edit;

interface Tool {
  id: string;
  label: string;
  keys?: string;
  icon: ReactNode;
  run: Command;
  /** Starts a new group in the toolbar. */
  group?: boolean;
}

const inline = (style: InlineStyle): Command => (t, s) => toggleInline(t, s, style);
const block = (style: BlockStyle): Command => (t, s) => toggleBlock(t, s, style);

const TOOLS: Tool[] = [
  { id: "heading", label: "Heading", icon: <HeadingIcon />, run: block("heading") },
  { id: "bold", label: "Bold", keys: `${MOD}B`, icon: <BoldIcon />, run: inline("bold") },
  { id: "italic", label: "Italic", keys: `${MOD}I`, icon: <ItalicIcon />, run: inline("italic") },
  { id: "strike", label: "Strikethrough", keys: `${MOD}${SHIFT}X`, icon: <StrikethroughIcon />, run: inline("strike") },
  { id: "link", label: "Link", keys: `${MOD}K`, icon: <LinkIcon />, run: (t, s) => insertLink(t, s), group: true },
  { id: "code", label: "Code", keys: `${MOD}E`, icon: <CodeIcon />, run: inline("code") },
  { id: "codeblock", label: "Code block", icon: <SquareCodeIcon />, run: codeBlock },
  { id: "quote", label: "Quote", keys: `${MOD}${SHIFT}.`, icon: <QuoteIcon />, run: block("quote") },
  { id: "bullet", label: "Bulleted list", keys: `${MOD}${SHIFT}8`, icon: <ListIcon />, run: block("bullet"), group: true },
  { id: "number", label: "Numbered list", keys: `${MOD}${SHIFT}7`, icon: <ListOrderedIcon />, run: block("number") },
  { id: "task", label: "Checklist", keys: `${MOD}${SHIFT}9`, icon: <ListChecksIcon />, run: block("task") },
];

/** Keyboard shortcuts, by key (with the modifier held). */
function shortcut(e: KeyboardEvent): Command | null {
  if (!(e.metaKey || e.ctrlKey) || e.altKey) return null;
  const key = e.key.toLowerCase();
  if (!e.shiftKey) {
    if (key === "b") return inline("bold");
    if (key === "i") return inline("italic");
    if (key === "e") return inline("code");
    if (key === "k") return (t, s) => insertLink(t, s);
    return null;
  }
  if (key === "x") return inline("strike");
  if (e.code === "Period") return block("quote");
  if (e.code === "Digit8") return block("bullet");
  if (e.code === "Digit7") return block("number");
  if (e.code === "Digit9") return block("task");
  return null;
}

export interface MarkdownInputProps {
  value: string;
  onChange: (value: string) => void;
  label: string;
  placeholder?: string;
  autoFocus?: boolean;
  maxLength?: number;
  /** Rows of text the box starts at; it grows as you type. */
  rows?: number;
  /** ⌘/Ctrl+Enter. */
  onSubmit?: () => void;
  /** Escape. */
  onCancel?: () => void;
  /** Focus left the whole editor (text and toolbar), e.g. to save on click-away. */
  onLeave?: () => void;
  /** Offer a preview of the rendered Markdown (off where the text is shown rendered anyway). */
  preview?: boolean;
  /** Controls after the toolbar, such as a send button. */
  actions?: ReactNode;
  className?: string;
}

/**
 * A Markdown editor: a text box that grows, with a formatting toolbar,
 * shortcuts, lists that continue on Enter, Tab to nest list items, pasted
 * links over selected words, and a preview. The text stays plain Markdown,
 * so what you type is exactly what's saved.
 */
export function MarkdownInput({
  value,
  onChange,
  label,
  placeholder,
  autoFocus,
  maxLength,
  rows = 3,
  onSubmit,
  onCancel,
  onLeave,
  preview = true,
  actions,
  className,
}: MarkdownInputProps) {
  const ref = useRef<HTMLTextAreaElement>(null);
  const pending = useRef<Selection | null>(null);
  const [previewing, setPreviewing] = useState(false);
  const [tool, setTool] = useState(0);
  const toolRefs = useRef<Array<HTMLButtonElement | null>>([]);

  // Grow with the text; restore the selection an edit asked for once React has rendered its value.
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    el.style.height = "0";
    el.style.height = `${el.scrollHeight + 2}px`;
    if (pending.current) {
      el.setSelectionRange(pending.current.start, pending.current.end);
      pending.current = null;
    }
  }, [value, previewing]);

  /** Applies an edit as typing, so the browser's undo (⌘Z) undoes it in one step. */
  const apply = (edit: Edit) => {
    const el = ref.current;
    if (!el) return;
    const expected = el.value.slice(0, edit.from) + edit.insert + el.value.slice(edit.to);
    if (maxLength && expected.length > maxLength) return;
    el.focus();
    el.setSelectionRange(edit.from, edit.to);
    const typed = edit.insert ? document.execCommand("insertText", false, edit.insert) : edit.from === edit.to || document.execCommand("delete");
    if (!typed || el.value !== expected) onChange(expected);
    pending.current = edit.select;
    el.setSelectionRange(edit.select.start, edit.select.end);
  };

  const runCommand = (command: Command) => {
    const el = ref.current;
    if (!el) return;
    apply(command(el.value, { start: el.selectionStart, end: el.selectionEnd }));
  };

  const onKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    const el = e.currentTarget;
    const sel = { start: el.selectionStart, end: el.selectionEnd };
    if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {
      if (onSubmit) {
        e.preventDefault();
        onSubmit();
      }
      return;
    }
    if (e.key === "Escape" && onCancel) {
      e.preventDefault();
      e.stopPropagation();
      onCancel();
      return;
    }
    if ((e.metaKey || e.ctrlKey) && e.shiftKey && e.key.toLowerCase() === "p" && preview) {
      e.preventDefault();
      setPreviewing(true);
      return;
    }
    const command = shortcut(e);
    if (command) {
      e.preventDefault();
      apply(command(el.value, sel));
      return;
    }
    if (e.key === "Enter" && !e.shiftKey && !e.altKey && !e.nativeEvent.isComposing) {
      const edit = continueBlock(el.value, sel);
      if (edit) {
        e.preventDefault();
        apply(edit);
      }
      return;
    }
    if (e.key === "Tab" && !e.metaKey && !e.ctrlKey && !e.altKey) {
      const edit = indentList(el.value, sel, e.shiftKey);
      if (edit) {
        e.preventDefault();
        apply(edit);
      }
    }
  };

  const onPaste = (e: ClipboardEvent<HTMLTextAreaElement>) => {
    const el = e.currentTarget;
    const edit = pasteLink(el.value, { start: el.selectionStart, end: el.selectionEnd }, e.clipboardData.getData("text/plain"));
    if (edit) {
      e.preventDefault();
      apply(edit);
    }
  };

  const onBlur = (e: FocusEvent<HTMLDivElement>) => {
    if (onLeave && !e.currentTarget.contains(e.relatedTarget as Node | null)) onLeave();
  };

  // The toolbar is one Tab stop; arrow keys move between its buttons.
  const onToolbarKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const last = TOOLS.length - 1;
    const next = e.key === "ArrowRight" ? (tool === last ? 0 : tool + 1) : e.key === "ArrowLeft" ? (tool === 0 ? last : tool - 1) : e.key === "Home" ? 0 : e.key === "End" ? last : null;
    if (next === null) return;
    e.preventDefault();
    setTool(next);
    toolRefs.current[next]?.focus();
  };

  return (
    <div className={cx("tk-mdi", className)} data-filled={value.trim() ? "" : undefined} onBlur={onBlur}>
      {previewing ? (
        <div className="tk-mdi-preview" aria-label={`${label}: preview`} role="region">
          {value.trim() ? <Markdown source={value} /> : <p className="tk-quiet">Nothing to preview.</p>}
        </div>
      ) : (
        <textarea
          ref={ref}
          className="tk-mdi-text"
          value={value}
          rows={rows}
          aria-label={label}
          placeholder={placeholder}
          autoFocus={autoFocus}
          maxLength={maxLength}
          onChange={(e) => onChange(e.currentTarget.value)}
          onKeyDown={onKeyDown}
          onPaste={onPaste}
        />
      )}
      <div className="tk-mdi-bar">
        <div role="toolbar" aria-label="Formatting" className="tk-mdi-tools" onKeyDown={onToolbarKey} aria-disabled={previewing || undefined}>
          {TOOLS.map((t, i) => (
            <span key={t.id} className="tk-mdi-tool-wrap" data-group={t.group || undefined}>
              <button
                ref={(el) => {
                  toolRefs.current[i] = el;
                }}
                type="button"
                className="tk-mdi-tool"
                tabIndex={i === tool ? 0 : -1}
                aria-label={t.keys ? `${t.label} (${t.keys})` : t.label}
                title={t.keys ? `${t.label} (${t.keys})` : t.label}
                disabled={previewing}
                // Keep the text's focus and selection when clicking a tool.
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => {
                  setTool(i);
                  runCommand(t.run);
                }}
              >
                {t.icon}
              </button>
            </span>
          ))}
        </div>
        <span className="tk-mdi-spacer" />
        {preview ? (
          <button
            type="button"
            className="tk-mdi-tool tk-mdi-preview-toggle"
            aria-pressed={previewing}
            aria-label="Preview"
            title={previewing ? "Back to writing" : `Preview (${MOD}${SHIFT}P)`}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => {
              setPreviewing((p) => !p);
              if (previewing) requestAnimationFrame(() => ref.current?.focus());
            }}
          >
            {previewing ? <PencilIcon /> : <EyeIcon />}
            <span>{previewing ? "Write" : "Preview"}</span>
          </button>
        ) : null}
        {actions}
      </div>
    </div>
  );
}

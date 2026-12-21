/*
 * Editing Markdown as text: each command takes the text and the selection
 * and returns one replacement (a range and what goes there) plus where the
 * selection lands. The editor applies it with insertText, so every command
 * is a single step on the browser's undo stack.
 */

export interface Selection {
  start: number;
  end: number;
}

export interface Edit {
  /** The range of the original text to replace. */
  from: number;
  to: number;
  insert: string;
  /** The selection afterwards, in the new text. */
  select: Selection;
}

export type InlineStyle = "bold" | "italic" | "strike" | "code";
export type BlockStyle = "heading" | "quote" | "bullet" | "number" | "task";

const INLINE: Record<InlineStyle, { mark: string; placeholder: string }> = {
  bold: { mark: "**", placeholder: "bold text" },
  italic: { mark: "_", placeholder: "italic text" },
  strike: { mark: "~~", placeholder: "struck text" },
  code: { mark: "`", placeholder: "code" },
};

/** Wraps the selection in a style's marks, or unwraps it if it's already wrapped. */
export function toggleInline(text: string, sel: Selection, style: InlineStyle): Edit {
  const { mark, placeholder } = INLINE[style];
  const n = mark.length;
  const selected = text.slice(sel.start, sel.end);

  // The marks sit just outside the selection: **|bold|**
  if (text.slice(sel.start - n, sel.start) === mark && text.slice(sel.end, sel.end + n) === mark && sel.start - n >= 0) {
    return { from: sel.start - n, to: sel.end + n, insert: selected, select: { start: sel.start - n, end: sel.end - n } };
  }
  // The selection includes its marks: |**bold**|
  if (selected.length >= 2 * n && selected.startsWith(mark) && selected.endsWith(mark)) {
    const inner = selected.slice(n, -n);
    return { from: sel.start, to: sel.end, insert: inner, select: { start: sel.start, end: sel.start + inner.length } };
  }
  // Code that spans lines becomes a fenced block.
  if (style === "code" && selected.includes("\n")) return codeBlock(text, sel);

  // Marks can't hug spaces (`** bold **` isn't bold), so keep the selection's edges outside them.
  const lead = selected.length - selected.trimStart().length;
  const trail = selected.length - selected.trimEnd().length;
  const inner = selected.trim() || placeholder;
  const from = sel.start + (selected.trim() ? lead : 0);
  const to = sel.end - (selected.trim() ? trail : 0);
  return { from, to, insert: mark + inner + mark, select: { start: from + n, end: from + n + inner.length } };
}

/** A fenced code block around the selected lines, or an empty one at the caret. */
export function codeBlock(text: string, sel: Selection): Edit {
  const { from, to } = lineRange(text, sel);
  const body = text.slice(from, to);
  const before = from > 0 && text[from - 1] !== "\n" ? "\n" : "";
  const insert = `${before}\`\`\`\n${body}\n\`\`\``;
  const start = from + before.length + 4;
  return { from, to, insert, select: { start, end: start + body.length } };
}

const URL_LIKE = /^(https?:\/\/|mailto:)\S+$/i;

/** A link: the selected words become its text (with "url" selected to type over), or a selected URL its target. */
export function insertLink(text: string, sel: Selection, url?: string): Edit {
  const selected = text.slice(sel.start, sel.end);
  if (!url && URL_LIKE.test(selected.trim())) {
    const insert = `[](${selected.trim()})`;
    return { from: sel.start, to: sel.end, insert, select: { start: sel.start + 1, end: sel.start + 1 } };
  }
  const label = selected || "link text";
  const target = url ?? "url";
  const insert = `[${label}](${target})`;
  if (url) return { from: sel.start, to: sel.end, insert, select: { start: sel.start + insert.length, end: sel.start + insert.length } };
  if (!selected) return { from: sel.start, to: sel.end, insert, select: { start: sel.start + 1, end: sel.start + 1 + label.length } };
  const start = sel.start + label.length + 3;
  return { from: sel.start, to: sel.end, insert, select: { start, end: start + target.length } };
}

/** Pasting a URL over selected words links them instead of replacing them. */
export function pasteLink(text: string, sel: Selection, pasted: string): Edit | null {
  const url = pasted.trim();
  const selected = text.slice(sel.start, sel.end);
  if (!selected || selected.includes("\n") || URL_LIKE.test(selected.trim()) || !URL_LIKE.test(url)) return null;
  return insertLink(text, sel, url);
}

/** The whole lines the selection touches. */
function lineRange(text: string, sel: Selection): { from: number; to: number } {
  const from = text.lastIndexOf("\n", sel.start - 1) + 1;
  // A selection ending at the start of a line doesn't include that line.
  const end = sel.end > sel.start && text[sel.end - 1] === "\n" ? sel.end - 1 : sel.end;
  const next = text.indexOf("\n", end);
  return { from, to: next === -1 ? text.length : next };
}

const LIST_MARKER = /^(\s*)([-*+] \[[ xX]\] |[-*+] |\d+[.)] )/;
const BLOCK_TEST: Record<BlockStyle, RegExp> = {
  heading: /^#{1,6} /,
  quote: /^> ?/,
  bullet: /^\s*[-*+] (?!\[[ xX]\] )/,
  number: /^\s*\d+[.)] /,
  task: /^\s*[-*+] \[[ xX]\] /,
};

/** Starts or ends a heading, quote or list on every selected line. */
export function toggleBlock(text: string, sel: Selection, style: BlockStyle): Edit {
  const { from, to } = lineRange(text, sel);
  const lines = text.slice(from, to).split("\n");
  const content = lines.filter((l) => l.trim());
  const on = content.length > 0 && content.every((l) => BLOCK_TEST[style].test(l));

  let n = 0;
  const next = lines.map((line) => {
    if (!line.trim() && lines.length > 1) return line;
    if (on) return style === "heading" ? line.replace(/^#{1,6} /, "") : style === "quote" ? line.replace(/^> ?/, "") : line.replace(LIST_MARKER, "$1");
    // Switching list types replaces the old marker rather than stacking a new one.
    const bare = style === "heading" ? line.replace(/^#{1,6} /, "") : style === "quote" ? line : line.replace(LIST_MARKER, "$1");
    const indent = style === "heading" || style === "quote" ? "" : (/^\s*/.exec(bare)?.[0] ?? "");
    const rest = bare.slice(indent.length);
    n += 1;
    const marker = { heading: "## ", quote: "> ", bullet: "- ", number: `${n}. `, task: "- [ ] " }[style];
    return indent + marker + rest;
  });
  const insert = next.join("\n");
  // A single line keeps the caret at the end of its text; several stay selected.
  const select = lines.length === 1 ? { start: from + insert.length, end: from + insert.length } : { start: from, end: from + insert.length };
  return { from, to, insert, select };
}

/**
 * Enter inside a list or quote: the next line gets the same marker (the next
 * number, an unchecked box). Enter on an empty item ends the list instead.
 * Returns null where Enter should just be Enter.
 */
export function continueBlock(text: string, sel: Selection): Edit | null {
  if (sel.start !== sel.end) return null;
  const from = text.lastIndexOf("\n", sel.start - 1) + 1;
  const lineEnd = text.indexOf("\n", sel.start);
  const line = text.slice(from, lineEnd === -1 ? text.length : lineEnd);
  const list = /^(\s*)(?:([-*+]) \[[ xX]\] |([-*+]) |(\d+)([.)]) )/.exec(line);
  const quote = list ? null : /^> ?/.exec(line);
  const match = list ?? quote;
  if (!match) return null;
  // The caret is in the marker itself: let Enter break the line as usual.
  if (sel.start - from < match[0].length) return null;

  if (!line.slice(match[0].length).trim()) {
    // An empty item: drop its marker and leave the list.
    const to = from + line.length;
    return { from, to, insert: "", select: { start: from, end: from } };
  }
  let marker = "> ";
  if (list) {
    const [, indent = "", taskBullet, bullet, number, delim] = list;
    marker = indent + (taskBullet ? `${taskBullet} [ ] ` : bullet ? `${bullet} ` : `${Number(number) + 1}${delim} `);
  }
  const insert = `\n${marker}`;
  return { from: sel.start, to: sel.end, insert, select: { start: sel.start + insert.length, end: sel.start + insert.length } };
}

/**
 * Tab and Shift+Tab nest and un-nest list items. Outside a list, Tab is left
 * to move focus, so the editor never traps the keyboard.
 */
export function indentList(text: string, sel: Selection, outdent: boolean): Edit | null {
  const { from, to } = lineRange(text, sel);
  const lines = text.slice(from, to).split("\n");
  if (!lines.every((l) => !l.trim() || LIST_MARKER.test(l))) return null;
  const next = lines.map((l) => {
    if (!l.trim()) return l;
    // Nested items line up under the parent's text: two spaces for "- ", three for "1. ".
    const width = /^\s*\d/.test(l) ? 3 : 2;
    if (!outdent) return " ".repeat(width) + l;
    const lead = /^ */.exec(l)?.[0].length ?? 0;
    return l.slice(Math.min(lead, width));
  });
  const insert = next.join("\n");
  if (insert === lines.join("\n")) return null;
  const shift = (next[0]?.length ?? 0) - (lines[0]?.length ?? 0);
  const select =
    sel.start === sel.end
      ? { start: Math.max(from, sel.start + shift), end: Math.max(from, sel.start + shift) }
      : { start: from, end: from + insert.length };
  return { from, to, insert, select };
}

/**
 * Puts `snippet` (an image, say) at the cursor on a line of its own, replacing
 * any selection, with the cursor after it.
 */
export function insertOnOwnLine(text: string, sel: Selection, snippet: string): Edit {
  const before = sel.start > 0 && text[sel.start - 1] !== "\n" ? "\n" : "";
  const after = sel.end < text.length && text[sel.end] !== "\n" ? "\n" : "";
  const insert = `${before}${snippet}${after}`;
  const cursor = sel.start + before.length + snippet.length;
  return { from: sel.start, to: sel.end, insert, select: { start: cursor, end: cursor } };
}

/**
 * Swaps the first `find` for `replacement` (an upload's placeholder for its
 * image), keeping the cursor where it was relative to the text. Null when
 * `find` is gone, e.g. the person deleted the placeholder meanwhile.
 */
export function replaceOnce(text: string, sel: Selection, find: string, replacement: string): Edit | null {
  const from = text.indexOf(find);
  if (from < 0) return null;
  const to = from + find.length;
  const shift = (at: number) => (at >= to ? at + replacement.length - find.length : at > from ? from + replacement.length : at);
  return { from, to, insert: replacement, select: { start: shift(sel.start), end: shift(sel.end) } };
}

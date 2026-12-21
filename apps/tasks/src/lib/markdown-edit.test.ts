import { describe, expect, it } from "vitest";
import { codeBlock, continueBlock, indentList, insertLink, insertOnOwnLine, pasteLink, replaceOnce, toggleBlock, toggleInline, type Edit } from "./markdown-edit";

/** Applies an edit, marking the resulting selection as [ ] or a caret as |. */
function run(text: string, edit: Edit | null): string {
  if (!edit) return "(none)";
  const out = text.slice(0, edit.from) + edit.insert + text.slice(edit.to);
  const { start, end } = edit.select;
  return start === end ? `${out.slice(0, start)}|${out.slice(start)}` : `${out.slice(0, start)}[${out.slice(start, end)}]${out.slice(end)}`;
}

const at = (start: number, end = start) => ({ start, end });

describe("toggleInline", () => {
  it("wraps the selection and keeps it selected", () => {
    expect(run("make it bold", toggleInline("make it bold", at(8, 12), "bold"))).toBe("make it **[bold]**");
  });
  it("unwraps when the marks surround the selection", () => {
    expect(run("a **b** c", toggleInline("a **b** c", at(4, 5), "bold"))).toBe("a [b] c");
  });
  it("unwraps when the selection includes the marks", () => {
    expect(run("a ~~b~~ c", toggleInline("a ~~b~~ c", at(2, 7), "strike"))).toBe("a [b] c");
  });
  it("inserts a placeholder at a caret", () => {
    expect(run("x ", toggleInline("x ", at(2), "italic"))).toBe("x _[italic text]_");
  });
  it("keeps surrounding spaces outside the marks", () => {
    expect(run("a word b", toggleInline("a word b", at(1, 7), "bold"))).toBe("a **[word]** b");
  });
  it("turns multi-line code into a fenced block", () => {
    expect(run("x = 1\ny = 2", toggleInline("x = 1\ny = 2", at(0, 11), "code"))).toBe("```\n[x = 1\ny = 2]\n```");
  });
});

describe("codeBlock", () => {
  it("fences the current line", () => {
    expect(run("run it", codeBlock("run it", at(2)))).toBe("```\n[run it]\n```");
  });
});

describe("links", () => {
  it("links selected words and selects the url to type over", () => {
    expect(run("see docs", insertLink("see docs", at(4, 8)))).toBe("see [docs]([url])");
  });
  it("uses a selected URL as the target", () => {
    expect(run("https://x.dev", insertLink("https://x.dev", at(0, 13)))).toBe("[|](https://x.dev)");
  });
  it("selects the placeholder text at a caret", () => {
    expect(run("", insertLink("", at(0)))).toBe("[[link text]](url)");
  });
  it("links words when a URL is pasted over them", () => {
    expect(run("read the spec", pasteLink("read the spec", at(9, 13), "https://spec.dev "))).toBe("read the [spec](https://spec.dev)|");
  });
  it("leaves other pastes alone", () => {
    expect(pasteLink("read the spec", at(9, 13), "not a url")).toBeNull();
    expect(pasteLink("read", at(4), "https://spec.dev")).toBeNull();
  });
});

describe("toggleBlock", () => {
  it("makes lines a list and numbers them", () => {
    expect(run("a\nb", toggleBlock("a\nb", at(0, 3), "number"))).toBe("[1. a\n2. b]");
  });
  it("removes the marker when every line has it", () => {
    expect(run("- a\n- b", toggleBlock("- a\n- b", at(0, 7), "bullet"))).toBe("[a\nb]");
  });
  it("switches one list type for another", () => {
    expect(run("- a", toggleBlock("- a", at(1), "task"))).toBe("- [ ] a|");
  });
  it("headings and quotes", () => {
    expect(run("Title", toggleBlock("Title", at(2), "heading"))).toBe("## Title|");
    expect(run("> said", toggleBlock("> said", at(3), "quote"))).toBe("said|");
  });
});

describe("continueBlock", () => {
  it("continues bullets, numbers, tasks and quotes", () => {
    expect(run("- a", continueBlock("- a", at(3)))).toBe("- a\n- |");
    expect(run("  9. a", continueBlock("  9. a", at(6)))).toBe("  9. a\n  10. |");
    expect(run("- [x] a", continueBlock("- [x] a", at(7)))).toBe("- [x] a\n- [ ] |");
    expect(run("> a", continueBlock("> a", at(3)))).toBe("> a\n> |");
  });
  it("ends the list on an empty item", () => {
    expect(run("- a\n- ", continueBlock("- a\n- ", at(6)))).toBe("- a\n|");
  });
  it("is plain Enter outside lists", () => {
    expect(continueBlock("text", at(4))).toBeNull();
  });
});

describe("indentList", () => {
  it("nests and un-nests list items", () => {
    expect(run("- a", indentList("- a", at(3), false))).toBe("  - a|");
    expect(run("  - a", indentList("  - a", at(5), true))).toBe("- a|");
    expect(run("1. a", indentList("1. a", at(4), false))).toBe("   1. a|");
  });
  it("leaves Tab alone outside a list", () => {
    expect(indentList("text", at(2), false)).toBeNull();
    expect(indentList("- a", at(3), true)).toBeNull();
  });
});

describe("uploads", () => {
  it("go on a line of their own", () => {
    expect(insertOnOwnLine("ab", { start: 1, end: 1 }, "![x](u)")).toEqual({ from: 1, to: 1, insert: "\n![x](u)\n", select: { start: 9, end: 9 } });
    expect(insertOnOwnLine("", { start: 0, end: 0 }, "![x](u)").insert).toBe("![x](u)");
    expect(insertOnOwnLine("a\n", { start: 2, end: 2 }, "![x](u)").insert).toBe("![x](u)");
  });

  it("replace their placeholder once uploaded, keeping the cursor in place", () => {
    const text = "Hi\n![Uploading a.png…]()\nmore";
    const edit = replaceOnce(text, { start: text.length, end: text.length }, "![Uploading a.png…]()", "![a.png](https://cdn/x.png)");
    expect(edit).toMatchObject({ from: 3, insert: "![a.png](https://cdn/x.png)" });
    expect(edit!.select.start).toBe(text.length + "![a.png](https://cdn/x.png)".length - "![Uploading a.png…]()".length);
    expect(replaceOnce("gone", { start: 0, end: 0 }, "![Uploading a.png…]()", "x")).toBeNull();
  });
});

import DOMPurify from "dompurify";
import { Marked } from "marked";

/*
 * Notes and comments are Markdown written by people who may not be the
 * reader, so the HTML marked produces is always sanitized before it's
 * rendered. Links open in a new tab without access to this window.
 */

const marked = new Marked({ gfm: true, breaks: true, async: false });

let hooked = false;
function purifier() {
  if (!hooked) {
    DOMPurify.addHook("afterSanitizeAttributes", (node) => {
      if (node.tagName === "A") {
        node.setAttribute("target", "_blank");
        node.setAttribute("rel", "noopener noreferrer nofollow");
      }
      // Task lists render checkboxes; they're a picture of the note, not controls.
      if (node.tagName === "INPUT") node.setAttribute("disabled", "");
    });
    hooked = true;
  }
  return DOMPurify;
}

export function renderMarkdown(source: string): string {
  const html = marked.parse(source) as string;
  return purifier().sanitize(html, {
    USE_PROFILES: { html: true },
    FORBID_TAGS: ["style", "form", "iframe", "img"],
    FORBID_ATTR: ["style"],
  });
}

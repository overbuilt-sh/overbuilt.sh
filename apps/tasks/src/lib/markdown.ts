import DOMPurify from "dompurify";
import { Marked } from "marked";
import { runtimeConfig } from "@overbuilt/runtime";

/*
 * Notes and comments are Markdown written by people who may not be the
 * reader, so the HTML marked produces is always sanitized before it's
 * rendered. Links open in a new tab without access to this window.
 *
 * Images show only when they were uploaded to a task here: the api hands
 * those out only to people who can see the task. Any other image would tell
 * its owner who opened the note and when, so it renders as a link instead.
 */

const UPLOAD_ID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;

/** Whether an image URL is one of our uploads on the given api, and so safe to load. */
export function isUpload(src: string, apiUrl: string): boolean {
  const prefix = `${apiUrl}/tasks/v1/uploads/`;
  return apiUrl !== "" && src.startsWith(prefix) && UPLOAD_ID.test(src.slice(prefix.length));
}

export function isUploadedImage(src: string): boolean {
  // In development the api is proxied (no VITE_API_URL) but names files on its own port.
  return isUpload(src, runtimeConfig().apiUrl || (import.meta.env.DEV ? "http://localhost:7080" : ""));
}

function escape(text: string): string {
  return text.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
}

const marked = new Marked({
  gfm: true,
  breaks: true,
  async: false,
  renderer: {
    image({ href, title, text }) {
      if (!isUploadedImage(href)) return `<a href="${escape(href)}">${escape(text || href)}</a>`;
      const titleAttr = title ? ` title="${escape(title)}"` : "";
      return `<img src="${escape(href)}" alt="${escape(text)}"${titleAttr} loading="lazy" decoding="async">`;
    },
  },
});

let hooked = false;
function purifier() {
  if (!hooked) {
    DOMPurify.addHook("afterSanitizeAttributes", (node) => {
      if (node.tagName === "A") {
        // Files added to the task look like attachments.
        if (isUploadedImage(node.getAttribute("href") ?? "")) node.setAttribute("class", "tk-md-file");
        else node.removeAttribute("class");
        node.setAttribute("target", "_blank");
        node.setAttribute("rel", "noopener noreferrer nofollow");
      }
      // Task lists render checkboxes; they're a picture of the note, not controls.
      if (node.tagName === "INPUT") node.setAttribute("disabled", "");
      // Raw <img> tags in the Markdown get the same rule as ![]() images.
      if (node.tagName === "IMG") {
        const src = node.getAttribute("src") ?? "";
        if (!isUploadedImage(src)) node.removeAttribute("src");
        node.removeAttribute("srcset");
        node.setAttribute("referrerpolicy", "no-referrer");
      }
    });
    hooked = true;
  }
  return DOMPurify;
}

export function renderMarkdown(source: string): string {
  const html = marked.parse(source) as string;
  return purifier().sanitize(html, {
    USE_PROFILES: { html: true },
    FORBID_TAGS: ["style", "form", "iframe", "picture", "source", "video", "audio"],
    FORBID_ATTR: ["style"],
  });
}

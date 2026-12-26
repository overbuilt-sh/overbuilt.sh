/*
 * Which logo goes with a connected app. An app registers under a name of its
 * own choosing ("Claude Code (my-server)"), so this matches how known names
 * start. A name proves nothing: the logos make a list of apps you already
 * approved easier to scan, and must not appear where you decide to trust one.
 */

/** Name prefix (as `simplify` leaves it) to file in ./logos. `-color` files bring their own colours; the rest take the text colour. */
const LOGOS: Record<string, string> = {
  amp: "amp-color",
  antigravity: "antigravity-color",
  chatgpt: "openai",
  claude: "claude-color",
  "claude code": "claudecode-color",
  cline: "cline",
  codex: "codex-color",
  cursor: "cursor",
  devin: "devin-color",
  gemini: "gemini-color",
  "gemini cli": "geminicli-color",
  "github copilot": "githubcopilot",
  goose: "goose",
  grok: "grok",
  junie: "junie-color",
  "kilo code": "kilocode",
  kiro: "kiro-color",
  "le chat": "mistral-color",
  "lm studio": "lmstudio",
  lovable: "lovable-color",
  manus: "manus",
  mistral: "mistral-color",
  n8n: "n8n-color",
  notion: "notion",
  "open webui": "openwebui",
  openai: "openai",
  opencode: "opencode",
  openhands: "openhands-color",
  perplexity: "perplexity-color",
  replit: "replit-color",
  "roo code": "roocode",
  windsurf: "windsurf",
};

/** "Claude-Code (my-server)" to "claude code my server". */
const simplify = (name: string) => name.toLowerCase().replace(/[^a-z0-9]+/g, " ").trim();

/** The logo file for an app's name, by the longest known name it starts with; null if none. */
export function logoFor(appName: string): string | null {
  const name = `${simplify(appName)} `;
  const known = Object.keys(LOGOS)
    .filter((prefix) => name.startsWith(`${prefix} `))
    .sort((a, b) => b.length - a.length)[0];
  return known ? (LOGOS[known] ?? null) : null;
}

export const LOGO_FILES = Object.values(LOGOS);

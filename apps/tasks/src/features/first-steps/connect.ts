/*
 * How each AI app is connected: one command to paste, or one button. Keep in
 * step with "Connect your AI assistant" in the README.
 */

export interface ConnectApp {
  id: string;
  name: string;
  /** Whose logo to show, if not the name's. */
  logo?: string;
  /** A command to run in a terminal. */
  command?: (url: string) => string;
  /** A link that sets it up, and what its button says. */
  link?: { label: string; href: (url: string) => string };
  /** Show the address to paste. */
  address?: boolean;
  /** What to do, and what happens next. */
  hint: string;
}

const SERVER = "overbuilt";

export const CONNECT_APPS: ConnectApp[] = [
  {
    id: "claude-code",
    name: "Claude Code",
    command: (url) => `claude mcp add --transport http --scope user ${SERVER} ${url} && claude mcp login ${SERVER}`,
    hint: "Run this in your terminal, then sign in when your browser opens. Restart Claude Code if it's already running.",
  },
  {
    id: "codex",
    name: "Codex",
    command: (url) => `codex mcp add ${SERVER} --url ${url}`,
    hint: "Run this in your terminal, then sign in when your browser opens. Restart Codex if it's already running.",
  },
  {
    id: "cursor",
    name: "Cursor",
    link: {
      label: "Add to Cursor",
      href: (url) => `cursor://anysphere.cursor-deeplink/mcp/install?name=${SERVER}&config=${encodeURIComponent(btoa(JSON.stringify({ url })))}`,
    },
    hint: "Cursor opens and asks to install it. Then choose Connect there to sign in.",
  },
  {
    id: "vscode",
    name: "VS Code",
    logo: "GitHub Copilot",
    link: {
      label: "Add to VS Code",
      href: (url) => `vscode:mcp/install?${encodeURIComponent(JSON.stringify({ name: SERVER, type: "http", url }))}`,
    },
    hint: "VS Code opens and asks to install it. Start it there, and sign in when your browser opens.",
  },
  {
    id: "opencode",
    name: "OpenCode",
    command: (url) => `opencode mcp add ${SERVER} --global --url ${url} && opencode mcp auth ${SERVER}`,
    hint: "Run this in your terminal, then sign in when your browser opens.",
  },
  {
    id: "claude",
    name: "Claude",
    address: true,
    link: { label: "Open Claude's connectors", href: () => "https://claude.ai/settings/connectors" },
    hint: "In Claude's connector settings, add a custom connector, paste this address, and sign in.",
  },
  {
    id: "other",
    name: "Another app",
    address: true,
    hint: "Add this address wherever your app sets up MCP servers. It asks you to sign in the first time.",
  },
];

export const IMPORT_PROMPT =
  "Bring my to-dos into Overbuilt. Look for them in this folder (TODO files, notes, open issues) and in any other apps you're connected to. Show me the list first. Once I say it's right, make a project for each thing I'm working on, and add the tasks with priorities, and due dates if you know them.";

export const WORK_PROMPT =
  "Pick the most important task in Overbuilt that you can do yourself. Claim it, do it, and leave a comment on what you did before you complete it.";

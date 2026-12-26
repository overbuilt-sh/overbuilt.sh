<p align="center"><a href="https://overbuilt.sh"><img src="docs/brand/overbuilt-wordmark.png" alt="Overbuilt" width="420"></a></p>

<p align="center"><strong>Simple problems. Unreasonable engineering.</strong></p>

<p align="center"><a href="https://overbuilt.sh">Website</a> · <a href="https://tasks.overbuilt.sh">Open Tasks</a> · <a href="#connect-your-ai-assistant">Connect your AI assistant</a></p>

Overbuilt makes small, everyday tools and puts far more care into them than anyone asked for. The first one is **Tasks**.

## Tasks

A to-do list for you, the people you work with, and your AI assistant.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="apps/www/src/features/tasks/tasks-dark.webp">
  <img src="apps/www/src/features/tasks/tasks-light.webp" alt="A project in Overbuilt Tasks, with its tasks grouped by due date and one open beside the list.">
</picture>

- **See what needs you.** The home page shows what's overdue, due today, newly assigned to you or commented on, and says why each one is there.
- **Add things quickly.** Type `Send the invoice @fri !high #clients`, and the date, priority and tag are filled in.
- **Work together.** Share a project by email, assign tasks, and talk about them in the comments.
- **Keep everything in one place.** Add notes, subtasks, links and files to any task.
- **Put things in order.** Say which tasks block a task, and it's marked as blocked until they're done.
- **Get reminded.** Pick a time to be reminded, or snooze a task until you're ready for it.
- **Let your assistant help.** Ask it what's due this week, or have it turn your meeting notes into tasks.

**[Create an account](https://sso.overbuilt.sh/sign-up?return_to=https%3A%2F%2Ftasks.overbuilt.sh%2F)** to start.

## Connect your AI assistant

Your assistant can read and update your tasks. Add this address to any app that supports MCP, the standard way to connect assistants to other tools:

```
https://api.overbuilt.sh/tasks/v1/mcp
```

The first time, your browser opens so you can sign in and choose which projects it can use. There's no key to copy. You can disconnect it at any time under [Connected apps](https://sso.overbuilt.sh/connections).

### Claude Code

Run this, then sign in when your browser opens:

```bash
claude mcp add --transport http --scope user overbuilt https://api.overbuilt.sh/tasks/v1/mcp && claude mcp login overbuilt
```

### Codex

Run this, then sign in when your browser opens:

```bash
codex mcp add overbuilt --url https://api.overbuilt.sh/tasks/v1/mcp
```

### Claude

In **Settings → Connectors**, add a custom connector and paste the address.

### Cursor

Add this to `~/.cursor/mcp.json`:

```json
{
  "mcpServers": {
    "overbuilt": {
      "url": "https://api.overbuilt.sh/tasks/v1/mcp"
    }
  }
}
```

### VS Code

Add this to `.vscode/mcp.json`:

```json
{
  "servers": {
    "overbuilt": {
      "type": "http",
      "url": "https://api.overbuilt.sh/tasks/v1/mcp"
    }
  }
}
```

### OpenCode

Run this, then sign in when your browser opens:

```bash
opencode mcp add overbuilt --global --url https://api.overbuilt.sh/tasks/v1/mcp && opencode mcp auth overbuilt
```

### Things to ask

- "What needs my attention today?"
- "Add a task to the Website project to update the pricing page, due Friday."
- "Pick the next task in the Website project and do it."
- "Turn these notes into tasks and assign the design ones to Maya."

### Using more than one assistant

Before an assistant starts on a task, it claims it. The first one gets it, and the others are told it's taken and move on. You'll see who's working on what on the website, and you can take a task back at any time.

An assistant can't claim a task that's blocked by unfinished ones, so work gets done in the right order. Your assistant can set that up too: ask it to break a project into tasks and say what depends on what.

If an assistant stops halfway, its claim runs out by itself after 15 minutes. For longer work it can ask for up to 6 hours, or keep the task until it's done. A task kept that way stays taken until the assistant finishes or you take it back.

## The code

Everything here is open source. To run it yourself or change something, start with the [development guide](docs/development.md) and [how to contribute](CONTRIBUTING.md). Found a security problem? [Tell us privately](SECURITY.md).

The code is licensed under the [AGPL-3.0](LICENSE): you can use it, change it and host it, and if you run a modified version for others, you share your changes with them. The Overbuilt name, logo and fonts [aren't included](TRADEMARKS.md).

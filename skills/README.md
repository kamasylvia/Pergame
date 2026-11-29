# Pergame agent skills

Agent-side skills for using a Pergame instance as a shared knowledge base / memory store.
They follow the [Agent Skills specification](https://agentskills.io/specification), so any
skills-capable agent (Claude Code, Codex, Cursor, Copilot, OpenCode, …) can load them.

Pergame is a **cloud notebook** (PostgreSQL + S3). These skills talk to it over the built-in
MCP server — the local-files model of Obsidian does not apply.

## Contents

| Skill | Needs | Purpose |
|---|---|---|
| [`pergame-markdown`](./pergame-markdown/SKILL.md) | nothing | Pergame's Markdown dialect and field model, so written notes render correctly |
| [`pergame-mcp`](./pergame-mcp/SKILL.md) | instance URL + API token | MCP endpoint, tool contract, error codes, safe write workflow |
| [`pergame-memory`](./pergame-memory/SKILL.md) | same as `pergame-mcp` | Conventions for multi-agent shared memory (layout, templates, conflict handling) |

## Install

Copy the skill folders into your agent's skills directory:

```sh
cp -R skills/pergame-* ~/.claude/skills/          # Claude Code
cp -R skills/pergame-* ~/.copilot/skills/         # GitHub Copilot
```

Or install from the repository with an Agent Skills installer (it discovers the nested
folders):

```sh
npx skills add kamasylvia/Pergame
```

Each skill is a self-contained folder. Anything the skill needs at runtime (scripts, CLI
wrappers) can live inside it under `scripts/` — installers copy the whole directory, so a CLI
can ship with the skill. For Pergame the CLI is published as a separate package rather than
a per-platform binary, so the skill only references it by command name.

## Requirements

- `pergame-markdown` works offline; no instance needed.
- `pergame-mcp` / `pergame-memory`: a reachable Pergame instance and a personal API token
  (Settings → Tools → API tokens). The token acts as you — it can reach exactly what you can,
  over MCP and over the REST content API (`/api/nodes…`, resource upload/file reads). Account,
  token-management, admin, backup and plugin routes stay session-only.
- Never paste tokens into a note. Keep them in the agent's MCP config or environment.

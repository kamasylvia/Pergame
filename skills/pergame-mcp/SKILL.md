---
name: pergame-mcp
description: >-
  Connect an agent to a Pergame instance over MCP and use its tools safely. Use when reading,
  searching, creating, updating, moving, deleting or uploading Pergame notes and resources,
  or when setting up the pergame MCP server.
---

# Pergame MCP

Pergame exposes a streamable-HTTP MCP endpoint. A personal API token authenticates it;
the token **is** your user identity — same permissions as the UI, nothing more.

## Setup

```txt
URL:    https://<your-instance>/api/mcp
Header: Authorization: Bearer pgm_...
```

Claude Code:

```sh
claude mcp add --transport http pergame https://<your-instance>/api/mcp \
  --header "Authorization: Bearer pgm_..."
```

JSON-config clients:

```json
{
  "mcpServers": {
    "pergame": {
      "type": "http",
      "url": "https://<your-instance>/api/mcp",
      "headers": { "Authorization": "Bearer pgm_..." }
    }
  }
}
```

Create/revoke tokens in **Settings → Tools → API tokens**. The plaintext is shown once.

## Tools

| Tool | Arguments | Notes |
|---|---|---|
| `search_notes` | `query`, `limit?` (1–100, default 20) | Full-text over name, description, tags, content. Returns ids, relevance, snippet. |
| `list_children` | `folder_id?`, `limit?` (1–500, default 100), `offset?` | Omit `folder_id` for the top level. Returns `{children, total, offset, limit}`. |
| `read_note` | `id` | Returns `content`, `name`, `description`, `tags`, `role`, timestamps. |
| `read_resource` | `id`, `offset?`, `max_bytes?` | Text/code: UTF-8 content (2 MiB cap). Binary: base64 window (default 256 KiB, ≤2 MiB per call). |
| `create_note` | `folder_id?`, `name`, `content?`, `description?`, `tags?` | Creates a document (role 3). `content_compiled` is built on the next editor open. |
| `create_folder` | `folder_id?`, `name` | Creates a category (role 2). |
| `update_note` | `id`, `content?`, `name?`, `description?`, `tags?` | **Replaces** the whole `content` when given; an empty `description`/`tags` clears them. Resources accept rename only. |
| `move_node` | `id`, `new_folder_id?` | Owner/admin only; cannot move into itself or its subtree. |
| `delete_node` | `id` | Soft delete → recycle bin (recoverable in the UI). |
| `upload_resource` | `folder_id?`, `filename`, `content?` **or** `content_base64?`, `content_type?` | Exactly one payload. Returns `id` and `embed_url` (`/api/resources/<id>/file/<name>`). |

No batch API and no append primitive. `description` (≤250 chars) and `tags`
(comma-separated, ≤250 chars) are writable through `create_note`/`update_note`.

## Tokens on REST

The same token authenticates the REST content API — useful for CLIs and scripts without an MCP
client: `/api/nodes…` (read/write/search/DQL), `POST /api/resources` and
`/api/resources/{id}/file…`, and `GET /api/users/@me`. Account, token-management, admin,
backup and plugin routes reject tokens (403); they need the browser session.

## Safe write workflow

1. `search_notes` first — avoid duplicates and find the canonical note.
2. `read_note` before `update_note` (full-content replacement).
3. Keep notes small; append = read → merge → `update_note` (read-modify-write).
4. Check `updated_timestamp` from your read. There is no server-side version precondition yet;
   if another writer changed the note meanwhile, re-read and merge instead of overwriting.
5. Upload attachments with `upload_resource`, then embed the returned URL.
6. `delete_node` is recoverable, but still confirm the id with `read_note`.

## Errors (JSON-RPC)

| Code | Meaning |
|---|---|
| `-32602` | Invalid params (bad id, empty name, nothing to update, forbidden move) |
| `-32001` | Unauthorized (bad/revoked token) |
| `-32002` | Not found |
| `-32003` | Forbidden (no permission for this action) |
| `-32009` | Conflict |
| `-32023` | Instance is locked by a backup (`reason: backup_in_progress`); retry later |

Writes are audited in the instance log (`mcp.tool.*`). Do not retry a write blindly after an
error: re-read first.

## Freshness

`create_note` / `update_note` set `content_compiled = null`; HTML is compiled when the note is
next opened in the UI. That is expected — the Markdown is authoritative.

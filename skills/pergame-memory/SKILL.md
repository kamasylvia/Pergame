---
name: pergame-memory
description: >-
  Shared-memory conventions for multiple agents using a Pergame instance. Use when storing
  decisions, project context, handoffs or long-term memory across agents and sessions, or
  when deciding where and how to write memory notes.
---

# Pergame shared memory

Pergame is the shared store; each agent is a writer. The goal is memory that any other agent
can find with `search_notes` and trust. Structure comes from folders, note names, tags and
templates — `description` and `tags` are writable through `create_note`/`update_note`.

## Layout

```
Agent Memory/                     folder at the top level (create once)
  projects/<project>/             one folder per project
    decisions/                    decision records
    context/                      background facts, links, glossary
    handoffs/                     session handoff notes
  daily/                          YYYY-MM-DD.md when a daily log is useful
```

Resolve folders with `list_children` before creating: reuse an existing folder with the same
name instead of making a near-duplicate.

## Note naming

- Decision: `YYYY-MM-DD-<short-topic>.md`
- Context: `<topic>.md`
- Handoff: `YYYY-MM-DD-<agent>.md`
- Daily: `YYYY-MM-DD.md`

Keep one subject per note. If a note grows past a screen, split it and link the parts.
Tag cross-cutting notes (`memory, project-<name>, decision`) so search works across folders.

## Templates

Decision record:

```md
# Decision: <what>

- Date: YYYY-MM-DD
- Status: proposed | accepted | superseded
- Owner: <agent or person>

## Context

## Decision

## Consequences

## Links
- #<uuid> (related note)
```

Handoff:

```md
# Handoff YYYY-MM-DD — <agent>

## Done
## Open
## Next step
## Links
```

Facts to reuse (glossary, environment, people) get a plain `<topic>.md` with a one-line
definition at the top, then details.

## Write protocol

1. `search_notes "<topic>"` — reuse or update the existing note; do not create twins.
2. `read_note` before changing anything. MCP `update_note` replaces the whole content.
3. Append by read → merge → `update_note`, and check `updated_timestamp`: if it changed since
   your read, re-read and merge rather than overwrite.
4. Prefer small, orthogonal notes over one large memory file — fewer write conflicts.
5. Link related notes with `#<uuid>` (see the `pergame-markdown` skill).
6. Never store secrets, tokens, passwords or personal data in memory notes.
7. After a session, leave a handoff note if another agent may continue the work.

## Retrieval protocol

- Start broad: `search_notes` with project or topic words, then `list_children` on the
  project folder to see the shape of what exists.
- Read only what the task needs; snippets are for ranking, not for quoting.
- When a memory conflicts with the code or the repo, the code wins — update or supersede the
  memory note and say why.

## Concurrency

There is no server-side compare-and-swap. Multiple agents writing the same note can lose
updates (last write wins). Mitigations: one writer per note, small notes, re-read before
write, and record `updated_timestamp` in handoffs when a race is plausible.

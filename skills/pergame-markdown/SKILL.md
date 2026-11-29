---
name: pergame-markdown
description: >-
  Pergame's Markdown dialect and node model. Use when creating or editing notes in Pergame
  (via MCP or the editor) so the content renders: internal links, callouts/containers,
  dataview blocks, math, diagrams, attachments, and the title/description/tags field model.
---

# Pergame Markdown

Pergame renders CommonMark with extensions. Content lives in a node's `content` field; there
is **no vault folder**.

## Node fields and frontmatter

- `name` — the title.
- `description` — short summary (UI field, ≤250 chars).
- `tags` — comma-separated string (`project, decision`), UI field.
- `content` — the Markdown body.

A leading `---` block is parsed as a small YAML subset and rendered as a **read-only
properties table** (the block itself is stripped from the body). Use it only for extra
display properties:

```md
---
status: accepted
owner: codex
related: [auth, storage]
---
```

Title/description/tags are node fields, not frontmatter. Over MCP you can read
`description`/`tags` but `create_note`/`update_note` only set `name`/`content` — tags and
description are edited in the UI.

## Text

```md
# Heading 1 … ###### Heading 6

**bold** · _italic_ · __underline__ · ~~strikethrough~~
==highlight== · ^superscript^ · ~subscript~
`inline code` · $E = mc^2$
```

`__text__` is **underline** in Pergame, not bold. Use `**text**` for bold.
Never put a space inside the markers: `** 中文 **` is literal text, not bold.

Extended inline syntax:

```md
{color:blue}(coloured text)          named colour, follows the theme
[text]{color=#ef4444}                hex colour, no space before {
[[hint text]]                        inline tooltip marker
{{counterName}}                      auto-incrementing counter
```

## Blocks

```md
:::green Tip
Coloured callouts: green, grey, blue, yellow, red, teal. The word after the colour is the title.
:::

:::details More
Collapsed by default.
:::

:::frame Panel title
Layout cards: frame, card, panel. Also: definition, property, theorem, warning,
info-red, info-blue, info-teal. Close every container with ::: on its own line.
:::

:::mermaid
flowchart TD
A[Write] --> B[Review]
:::
```

Math: `$inline$` and `$$display$$` (KaTeX). Diagrams: `:::mermaid` or a ` ```mermaid ` fence.

## Dataview-style blocks

````md
```dataview
TABLE name, updated_timestamp FROM #project SORT updated_timestamp DESC
```

```children
```

```recent
```
````

`:::dataview`, `:::children`, `:::recent` are equivalent. `dataview` takes a DQL query;
`children` lists the current node's children; `recent` lists recently viewed documents.

## Internal links

A link to another node is `#` immediately followed by the node UUID (36 chars). The renderer
replaces it with the target's title.

```md
See #0192abcd-1234-7abc-8def-0123456789ab for the decision record.
Annotate as #annotation:0192abcd-1234-7abc-8def-0123456789ab when needed.
```

Legacy 15–20 digit IDs also resolve. Do not wrap the ID in angle brackets or add a space
after `#`.

## Links, images, attachments

```md
[external](https://example.com)
![alt text | 320x240](/api/resources/<resource-id>/file/<filename>)
```

Image size is optional (`640x`, `x240`, `640x360`). Upload files with MCP `upload_resource`
and use the returned `embed_url`; do not hotlink third-party images. Files with a known code
extension (`.ts`, `.py`, `.rs`, …) are rendered as code blocks. PDFs get an inline viewer.

## Writing rules

- Keep existing content when editing: MCP `update_note` replaces the whole `content` string.
- One fact per note; use headings instead of bold-only pseudo-sections.
- Prefer internal links over repeating content.
- Tables use GFM pipes; keep a header separator row.
- Do not invent syntax — if unsure, use plain Markdown.

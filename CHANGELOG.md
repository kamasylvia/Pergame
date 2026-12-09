# Changelog

All notable changes to Pergame. The fork's own version line starts at 0.0.4 (2026-11-12); earlier tags are upstream Alexandrie history.

## [0.0.26] - 2026-12-09

- Image host: required-field asterisks are red.

## [0.0.25] - 2026-12-09

- Image host: the provider form's labels reserve two lines and its inputs/selects share one height, so a wrapped label no longer misaligns the row.

## [0.0.23] - 2026-12-09

- File tree: right-click Move to / Clone to / Copy to now act on the whole cmd-click multi-selection instead of the single row.

- Image host: per-user PicGo-compatible providers (SM.MS, Imgur, GitHub, Qiniu, Aliyun, Tencent, Upyun, CloudFlare-ImgBed, generic HTTP) with encrypted configs; self-hosted providers split upload URL from public URL (HTTP allowed).
- Image host: transfer tools — CDN panel (whole library), document menu and editor toolbar (single doc) copy local or external media to the host; transfers unlock after a successful Test.
- Admin: single-administrator enforcement, role/username management, runtime registration toggle; deleting users needs MFA-first step-up confirmation.
- Admin: user table select-all fix, bulk delete into the ACTION column header, edit/delete action icons.
- Rebuild: scoped cross-instance rebuild with MFA-first token confirmation.
- Editor: markdown guide colors follow the active theme.

- MCP: remote clients no longer get `403 Host header is not allowed`; rmcp's loopback-only Host guard is disabled (`/api/mcp` still requires a bearer token).
- Editor: `Cmd/Ctrl+/` inside a fenced code block now uses that language's comment syntax (YAML `#`, JS `//`, SQL `--`, HTML `<!-- -->`, CSS `/* */`, …) and toggles off cleanly.

## [0.0.20] - 2026-11-30

- Folder overview: the recent-documents table becomes the Recent activity timeline shared with Home (day groups, times), grouped by view time.
- Folder overview: Directory heading and dataview labels/empty states follow the UI language (8 locales); fixes hardcoded Chinese strings under English.
- Directory tree: select-all checkbox moves before the Directory title, aligned with row checkboxes; the header rule spans the full width with the box centered on the title.
- API: token-auth REST content endpoints plus writable description/tags over MCP.
- Agent skills: shared-memory skills for external agents (`skills/`).
- CI: clippy no longer gates the missing-docs backlog.

- Editor: with autosave off, leaving with unsaved changes now asks first — Discard changes restores the document to how it was when the editor opened, Keep editing stays. Autosave on keeps saving on exit.
- Editor: Format document (toolbar, right group) and `Shift+Alt+F` run prettier over the markdown, then pangu CJK spacing over prose only; code fences, inline code and math stay untouched, and one undo reverts the format.

## [0.0.18] - 2026-11-29

- Copy to… in the node context menu: highlight a target in the tree or the fuzzy search, then confirm; rows show the current selection.
- Directory multi-delete menu entry shortened to "Delete".
- Secondary buttons inherit the base padding instead of overriding it.

## [0.0.17] - 2026-11-28

- README rewritten (fork note, differences, Pergame screenshots) and CHANGELOG started.
- Doc pages show the note title in the navbar; Trash uses a trash-can icon.
- Rust review nits: dead render-task branch made explicit, unused parameter and test helper removed.

## [0.0.16] - 2026-11-27

- Sticky dashboard chrome: page content scrolls inside `#dashboard-scroll` while the navbar stays fixed; TOC tracking, BackToTop and print styles follow the new scroller.
- Sidebar split: fixed header with an independently scrolling file tree on desktop; mobile keeps the legacy whole-sidebar scroll.
- Context-menu delete honors the tree multi-selection (bulk confirm dialog).
- Docs page: All/Recent segmented tabs (sticky, persisted), global recently-viewed list via DQL with viewed dates and order passthrough.
- Categories page: single frame with sticky search; list rows collapse to dividers.
- Built-in themes +3 (Ocean, Rose, Slate, each light/dark); code palettes +4 (Tokyo Night, Nord, One Light, Catppuccin Latte).

## [0.0.15] - 2026-11-26

- Settings: offsite backup targets merged into the Backup page.

## [0.0.14] - 2026-11-26

- PDF: stock viewer with SiYuan-style annotations, vendored pdf.js cmaps/fonts/wasm, in-page preview for plain PDF links, fluid side panel.
- Doc/folder settings move into right-side panels; per-note document size override; settings Other drawer drained.
- Directory tree: copy-to with deep copy, manual refresh, settings gear, MCP binary paging, resource chevron fix.
- Nodes: 50-char title limit lifted; uploads routed through named URLs with legacy resolution.
- Editor: hardened image paste/drop uploads; image-host adapter carries binary MCP uploads.

## [0.0.13] - 2026-11-23

- Web-clipper v0.5.0: per-type templates, browser rendering, plugin settings UI.
- Render channel: camoufox render endpoint, builtin camoufox-cli engine alongside external MCP, zhihu wall defeats and risk model, production stack recovery.
- Image-host adapter for uploads; code preview themes; admin fixes.
- Resources-out-of-tree overhaul; Move-to menu with searchable Clone/Move picker; clip progress pipeline end to end.

## [0.0.12] - 2026-11-21

- Released to production without a tag (rolled into the 0.0.13 notes above): web-clipper render batch, zhihu risk model, camofox network recovery.

## [0.0.11] - 2026-11-12

- Snapshot empty copy, dead DR i18n strings, sidebar spacing fixes.

## [0.0.10] - 2026-11-12

- Token-authed snapshot download links; zero-target zips live in S3 with user-chosen expiry.

## [0.0.9] - 2026-11-12

- Restore-from-zip button icon; WebDAV list prefix/self-skip and MKCOL status fixes.

## [0.0.8] - 2026-11-12

- WebDAV probe lists the store root instead of a double prefix.

## [0.0.7] - 2026-11-12

- S3 404 maps to NotFound so owner claim works on empty stores.

## [0.0.6] - 2026-11-12

- Backup target INSERT placeholder order and UUIDv7 ids repaired.

## [0.0.5] - 2026-11-12

- Full-backup rebuild: all entity ids unified on UUIDv7; snapshots write straight to user targets (fan-out removed); portable object-set zip; restore covers permissions, invitations, trash and profile with a force gate; account deletion with snapshot gate; backup/restore locking; dr-backup sidecar deleted.

## [0.0.4] - 2026-11-12

- Fork baseline: Collectanea→Pergame rename and branding (P mark, favicons), Rust backend on PostgreSQL, plugin system, MCP server, DQL dataview engine, trash bin, snapshot-target backup subsystem, self-contained and external compose models, same-origin proxy, amd64-only GHCR pipeline, first live NAS deployment.

import { EditorSelection, type Text } from '@codemirror/state';
import type { EditorView } from '@codemirror/view';
import { toggleComment as toggleMarkdownComment } from '@codemirror/commands';

/**
 * Cmd+/ inside a fenced code block must use that block's comment syntax.
 * CodeMirror's `toggleComment` reads the *markdown* language data, so it can
 * only produce `<!-- -->` — YAML, JS, SQL, … need their own markers.
 */

const LINE_COMMENTS: Record<string, string> = {};
for (const lang of [
  'yaml', 'yml', 'toml', 'python', 'py', 'shell', 'sh', 'bash', 'zsh', 'fish', 'ruby', 'rb',
  'perl', 'pl', 'r', 'powershell', 'ps1', 'pwsh', 'dockerfile', 'makefile', 'make', 'nginx',
  'ini', 'cfg', 'conf', 'graphql', 'gql', 'elixir', 'ex', 'exs',
]) {
  LINE_COMMENTS[lang] = '#';
}
for (const lang of [
  'js', 'javascript', 'ts', 'typescript', 'jsx', 'tsx', 'mjs', 'cjs', 'rust', 'rs', 'go',
  'golang', 'c', 'cpp', 'c++', 'cc', 'h', 'hpp', 'cs', 'csharp', 'java', 'kotlin', 'kt',
  'swift', 'scala', 'php', 'dart', 'jsonc', 'json5',
]) {
  LINE_COMMENTS[lang] = '//';
}
for (const lang of ['sql', 'lua', 'hs', 'haskell', 'ada']) LINE_COMMENTS[lang] = '--';
for (const lang of ['latex', 'tex', 'matlab', 'erlang']) LINE_COMMENTS[lang] = '%';
LINE_COMMENTS.mermaid = '%%';
LINE_COMMENTS.vim = '"';

const BLOCK_COMMENTS: Record<string, [string, string]> = {};
for (const lang of ['html', 'xml', 'svg', 'vue', 'markdown', 'md', 'mdx']) {
  BLOCK_COMMENTS[lang] = ['<!--', '-->'];
}
for (const lang of ['css', 'scss', 'less', 'glsl']) BLOCK_COMMENTS[lang] = ['/*', '*/'];

const FENCE = /^\s*(`{3,}|~{3,})(.*)$/;

/** Opens at `line` (1-based) with a language, closes on an equal-or-longer fence of the same char. */
function fenceLanguageAtLine(doc: Text, lineNumber: number): string | null {
  let fence: { char: string; length: number; lang: string; line: number } | null = null;

  for (let n = 1; n <= lineNumber; n++) {
    const match = FENCE.exec(doc.line(n).text);
    if (!fence) {
      if (match) {
        fence = {
          char: match[1]![0]!,
          length: match[1]!.length,
          lang: (match[2]!.trim().split(/\s+/)[0] ?? '').toLowerCase(),
          line: n,
        };
      }
      continue;
    }
    const closes = match && match[1]![0] === fence.char && match[1]!.length >= fence.length && !match[2]!.trim();
    if (closes) {
      if (n === lineNumber) return null; // the caret sits on the closing fence
      fence = null;
    }
  }

  if (!fence || fence.line === lineNumber) return null;
  return fence.lang || null;
}

/** Comment syntax for the fenced block containing `pos`, or null when outside one. */
export function fenceLanguageAt(doc: Text, pos: number): string | null {
  return fenceLanguageAtLine(doc, doc.lineAt(pos).number);
}

function applyLineComments(view: EditorView, prefix: string): void {
  const doc = view.state.doc;
  const lines = new Set<number>();
  for (const range of view.state.selection.ranges) {
    const first = doc.lineAt(range.from).number;
    const last = doc.lineAt(range.to).number;
    for (let n = first; n <= last; n++) lines.add(n);
  }

  const targets = [...lines].sort((a, b) => a - b).filter(n => doc.line(n).text.trim().length > 0);
  if (!targets.length) return;

  const commented = targets.every(n => doc.line(n).text.trimStart().startsWith(prefix));
  const changes = targets.map(n => {
    const line = doc.line(n);
    const indent = /^\s*/.exec(line.text)![0];
    const start = line.from + indent.length;
    if (!commented) return { from: start, insert: `${prefix} ` };
    const after = line.text.slice(indent.length + prefix.length);
    return { from: start, to: start + prefix.length + (after.startsWith(' ') ? 1 : 0) };
  });

  view.dispatch({ changes, scrollIntoView: true });
}

function applyBlockComment(view: EditorView, open: string, close: string): void {
  const range = view.state.selection.main;
  let from = range.from;
  let to = range.to;

  // No selection: wrap the current line's content, not an empty pair dropped
  // in front of it.
  if (from === to) {
    const line = view.state.doc.lineAt(from);
    const indent = /^\s*/.exec(line.text)![0].length;
    if (line.text.slice(indent).length) {
      from = line.from + indent;
      to = line.to;
    }
  }

  const selected = view.state.sliceDoc(from, to);

  if (selected.startsWith(open) && selected.endsWith(close)) {
    const inner = selected
      .slice(open.length, selected.length - close.length)
      .replace(/^ /, '')
      .replace(/ $/, '');
    view.dispatch({
      changes: { from, to, insert: inner },
      selection: EditorSelection.range(from, from + inner.length),
      scrollIntoView: true,
    });
    return;
  }

  const insert = `${open} ${selected} ${close}`;
  const innerStart = from + open.length + 1;
  view.dispatch({
    changes: { from, to, insert },
    selection: EditorSelection.range(innerStart, innerStart + selected.length),
    scrollIntoView: true,
  });
}

/** `Mod-/`: language-aware comment toggle with the markdown behaviour as fallback. */
export function toggleCommentSmart(view: EditorView): boolean {
  const { state } = view;
  const langs = new Set<string | null>();
  for (const range of state.selection.ranges) langs.add(fenceLanguageAt(state.doc, range.from));

  if (langs.size === 1) {
    const lang = [...langs][0];
    if (lang) {
      const line = LINE_COMMENTS[lang];
      if (line) {
        applyLineComments(view, line);
        return true;
      }
      const block = BLOCK_COMMENTS[lang];
      if (block) {
        applyBlockComment(view, block[0], block[1]);
        return true;
      }
      // Known fence but no comment syntax (JSON, plain text): swallow the
      // keystroke instead of inserting an invalid HTML comment.
      return true;
    }
  }

  return toggleMarkdownComment({ state, dispatch: tr => view.dispatch(tr) });
}

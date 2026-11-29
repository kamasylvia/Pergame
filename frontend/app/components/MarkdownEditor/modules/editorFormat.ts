import pangu from 'pangu/shared';

/**
 * Markdown control characters that pangu must not separate from their neighbours:
 * pangu is a plain-text tool, so `**中文**` would become `** 中文 **` and stop being bold.
 */
const SYNTAX = /(\*{1,3}|_{1,3}|~{1,2}|={1,2}|\^{1,2}|\|)/g;
/** Spans that pangu must never touch, even inside prose: inline code and inline math. */
const INLINE = /(`[^`\n]*`|\$\$[^$\n]*\$\$|\$[^$\n]+\$)/g;
/** Placeholder delimiters: private-use chars are neither CJK nor ASCII to pangu. */
const MASK_TOKEN = /\uE000([0-9a-z]+)\uE001/g;

/** Adds CJK/Latin spacing to prose while keeping markdown syntax intact. */
function spaceProse(part: string): string {
  const markers: string[] = [];
  const masked = part.replace(SYNTAX, marker => `\uE000${(markers.push(marker) - 1).toString(36)}\uE001`);
  return pangu.spaceText(masked).replace(MASK_TOKEN, (_, index: string) => markers[parseInt(index, 36)] ?? '');
}

/** Splits the document into prose and code/math blocks; only prose is reformatted. */
function spaceOutsideBlocks(text: string): string {
  const lines = text.split('\n');
  const out: string[] = [];
  const buffer: string[] = [];
  let fence: string | null = null;

  const flush = () => {
    if (!buffer.length) return;
    const spaced = buffer
      .join('\n')
      .split(INLINE)
      .map((part, index) => (index % 2 === 1 ? part : spaceProse(part)))
      .join('');
    out.push(...spaced.split('\n'));
    buffer.length = 0;
  };

  for (const line of lines) {
    const codeFence = /^\s*(`{3,}|~{3,})/.exec(line);
    const mathFence = /^\s*\$\$\s*$/.test(line);

    if (fence) {
      out.push(line);
      if (fence === '$$' ? mathFence : codeFence && codeFence[1]![0] === fence[0] && codeFence[1]!.length >= fence.length) fence = null;
      continue;
    }
    if (mathFence) {
      flush();
      fence = '$$';
      out.push(line);
      continue;
    }
    if (codeFence) {
      flush();
      fence = codeFence[1]!;
      out.push(line);
      continue;
    }
    buffer.push(line);
  }
  flush();

  return out.join('\n');
}

/** Prettier-formats the whole markdown document, then applies pangu CJK spacing to prose. */
export async function formatMarkdown(source: string): Promise<string> {
  const [prettierModule, markdownPluginModule] = await Promise.all([import('prettier/standalone'), import('prettier/plugins/markdown')]);
  const formatted = await prettierModule.default.format(source, {
    parser: 'markdown',
    plugins: [markdownPluginModule.default],
    proseWrap: 'preserve',
  });
  return spaceOutsideBlocks(formatted);
}

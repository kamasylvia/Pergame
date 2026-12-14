/** WeCom SCRM marketing material preview (`m-scrm.*` H5).
 *
 * The page is a Vue SPA: the fetched HTML is a 13 KB shell whose only text is
 * "Please enable JavaScript to continue.", so Readability finds nothing and
 * the generic website parser stores a bare link. The body it renders comes
 * from a public endpoint keyed by the `channel_id` in the URL — no session,
 * no cookie — so read that instead of rendering the page.
 */
import { htmlToMarkdown } from './website';
import type { ParsedContent, ParserContext } from '../types';

/** `…/h5/pages/slider/materialPreview?corp_id=…&channel_id=…` */
const PREVIEW_PATH = /\/h5\/pages\/slider\/materialPreview\/?$/i;

const API = 'https://scrm-api.iyouke.com/japi/chat-message/get-attachment-spread';

const RENDER_UA =
  'Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148';

interface SpreadResponse {
  error?: number;
  data?: {
    spread?: { title?: string; content?: string; attach_id?: number };
    attachment?: {
      file_name?: string;
      image_text?: string;
      jump_url?: string;
      content?: string;
    };
    user_name?: string;
  };
}

/** Parse a material preview page, or `null` when the URL is something else. */
export async function parseScrm(url: string, ctx: ParserContext): Promise<ParsedContent | null> {
  const parsed = new URL(url);
  if (!PREVIEW_PATH.test(parsed.pathname)) return null;
  const spreadId = Number(parsed.searchParams.get('channel_id'));
  if (!Number.isFinite(spreadId) || spreadId <= 0) return null;

  // No `content-type` header: the host's proxy allow-lists headers and sets
  // application/json itself whenever there is a body.
  const response = await ctx.proxy(API, {
    method: 'POST',
    headers: {
      'user-agent': RENDER_UA,
      accept: 'application/json',
      referer: url,
    },
    body: JSON.stringify({ spread_id: spreadId }),
  });
  if (response.status >= 400) throw new Error(`material API answered ${response.status}`);

  let payload: SpreadResponse;
  try {
    payload = JSON.parse(response.body) as SpreadResponse;
  } catch {
    throw new Error('material API returned no JSON');
  }
  const attachment = payload.data?.attachment;
  const spread = payload.data?.spread;
  const title = (spread?.title || attachment?.file_name || parsed.pathname).trim();
  const bodyHtml = attachment?.image_text?.trim() ?? '';
  if (!bodyHtml) {
    // Nothing to convert (image-only material): keep the title and its link.
    return {
      type: 'website',
      title,
      content: `[${title}](${url})\n`,
      url,
      description: '',
      images: 0,
    };
  }

  const { markdown, images } = await htmlToMarkdown(bodyHtml, url, ctx);
  return {
    type: 'website',
    title,
    content: markdown,
    description: (attachment?.content ?? spread?.content ?? '').slice(0, 240),
    url,
    tags: [],
    images,
    extra: { spreadId },
  };
}

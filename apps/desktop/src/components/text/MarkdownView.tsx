import Markdown, { defaultUrlTransform } from 'react-markdown';
import remarkGfm from 'remark-gfm';
import remarkMath from 'remark-math';
import { callouts } from './markdown/callouts';
import { ELEMENTS } from './markdown/elements';
import { FrontMatter } from './markdown/FrontMatter';
import { htmlWords } from './markdown/htmlWords';
import { type MarkdownParts, MarkdownPartsContext, sourced } from './markdown/markdownParts';
import { readFrontMatter } from './markdown/readFrontMatter';
import { revealTail } from './markdown/revealTail';

// Block and inline elements only: no HTML. Any other element GitHub's Markdown makes (a footnote)
// shows as its text.
const ALLOWED = [
  'table',
  'thead',
  'tbody',
  'tr',
  'th',
  'td',
  'del',
  'h1',
  'h2',
  'h3',
  'h4',
  'h5',
  'h6',
  'p',
  'em',
  'strong',
  'ul',
  'ol',
  'li',
  'blockquote',
  'pre',
  'code',
  'hr',
  'br',
  'a',
  // Drawn by `image` alone, so nothing remote ever loads.
  'img',
  // Only a task box: raw HTML is skipped, and Markdown makes no other.
  'input',
];

// `orders.py:22` reads as a URL scheme, which is dropped. Written as a relative path it can never be one.
const url = (value: string) =>
  defaultUrlTransform(value) ||
  (!/^(?:tel|sms|javascript|data|file):/i.test(value) && /^[^/?#:]+:\d+(:\d+)?$/.test(value)
    ? `./${value}`
    : '');

/**
 * GitHub's Markdown as inert React elements, its callouts as boxes and its front matter as a folded
 * table. A link or an image is underlined text unless the caller draws it. With `sourced`, each
 * element says where in the text it comes from (`data-from`, `data-to`). With `words`, what HTML says is
 * kept as plain words.
 */
export function MarkdownView({
  text,
  sourced: says,
  words,
  reveal,
  ...parts
}: MarkdownParts & { text: string; sourced?: boolean; words?: boolean; reveal?: boolean }) {
  const { rows, body } = readFrontMatter(text);
  return (
    <MarkdownPartsContext value={parts}>
      {rows.length > 0 && <FrontMatter rows={rows} />}
      <Markdown
        skipHtml
        urlTransform={url}
        remarkPlugins={[
          remarkGfm,
          callouts,
          ...(parts.math ? [remarkMath] : []),
          ...(words ? [htmlWords] : []),
        ]}
        rehypePlugins={[...(says ? [sourced] : []), ...(reveal ? [revealTail] : [])]}
        allowedElements={reveal ? [...ALLOWED, 'span'] : ALLOWED}
        unwrapDisallowed
        components={ELEMENTS}
      >
        {body}
      </Markdown>
    </MarkdownPartsContext>
  );
}

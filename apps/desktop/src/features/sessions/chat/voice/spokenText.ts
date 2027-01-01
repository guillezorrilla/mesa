const FENCE = /^\s*(`{3,}|~{3,})/;
const TABLE_RULE = /^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/;
const ITEM = /^\s*(?:[-*+]|\d+[.)])\s+(?:\[[ xX]\]\s+)?/;

const host = (url: string) => {
  try {
    return new URL(url).hostname.replace(/^www\./, '');
  } catch {
    return '';
  }
};

/** A line's words: links and images named, its marks left out. */
const words = (line: string) =>
  line
    .replace(/!\[([^\]]*)\]\([^)]*\)/g, (_, alt: string) => (alt ? `image: ${alt}` : 'an image'))
    .replace(/\[([^\]]+)\]\([^)]*\)/g, (_, text: string) =>
      /^https?:/.test(text) ? `a link to ${host(text)}` : `${text}, a link`,
    )
    .replace(
      /<?https?:\/\/[^\s<>)]*[^\s<>).,;:!?]>?/g,
      (url) => `a link to ${host(url.replace(/[<>]/g, ''))}`,
    )
    .replace(/`+([^`]*)`+/g, '$1')
    .replace(/(\*\*|__|~~)(.+?)\1/g, '$2')
    .replace(/(^|[^\w*])[*_]([^\s*_](?:.*?[^\s*_])?)[*_](?![\w*])/g, '$1$2')
    .replace(/<\/?[a-zA-Z][^>]*>/g, '')
    .replace(/\s+/g, ' ')
    .trim();

/**
 * A reply as it is read aloud, one part for each paragraph, heading and list item. Code blocks and
 * tables are named in their place.
 */
export function spokenText(markdown: string): string[] {
  const parts: string[] = [];
  let paragraph: string[] = [];
  const flush = () => {
    const said = words(paragraph.join(' '));
    if (/[\p{L}\p{N}]/u.test(said)) parts.push(said);
    paragraph = [];
  };
  const lines = markdown.split('\n');
  for (let at = 0; at < lines.length; at += 1) {
    const line = lines[at] ?? '';
    const fence = FENCE.exec(line)?.[1];
    if (fence) {
      flush();
      parts.push('Code block.');
      do at += 1;
      while (at < lines.length && !lines[at]?.trim().startsWith(fence));
    } else if (
      line.includes('|') &&
      lines[at + 1]?.includes('-') &&
      TABLE_RULE.test(lines[at + 1] ?? '')
    ) {
      flush();
      parts.push('Table.');
      while (lines[at + 1]?.includes('|')) at += 1;
    } else {
      const heading = /^\s*#{1,6}\s+/.test(line);
      if (!line.trim() || heading || ITEM.test(line)) flush();
      paragraph.push(
        line
          .replace(/^\s*(?:>\s?)+/, '')
          .replace(/^\s*#{1,6}\s+/, '')
          .replace(ITEM, ''),
      );
      if (heading) flush();
    }
  }
  flush();
  return parts;
}

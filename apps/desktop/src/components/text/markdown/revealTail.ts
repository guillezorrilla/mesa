import type { Node } from './markdownParts';

const graphemes = new Intl.Segmenter();
const shades = ['motion-safe:opacity-70', 'motion-safe:opacity-80', 'motion-safe:opacity-90'];

// Grade the newest characters by distance from the tip. Replaying an entrance
// animation on every delta would flash text the reader has already seen.
export const revealTail = () => (tree: Node) => {
  const paragraph = tree.children?.at(-1);
  if (paragraph?.tagName !== 'p') return;
  const words = paragraph.children;
  const last = words?.at(-1);
  if (!words || last?.type !== 'text' || !last.value) return;
  const segments = graphemes.segment(last.value);
  let end = last.value.length;
  const children: Node[] = [];
  for (const shade of shades) {
    if (!end) break;
    const start = segments.containing(Math.max(0, end - 10))?.index ?? 0;
    children.unshift({
      type: 'element',
      tagName: 'span',
      properties: { className: shade },
      children: [{ type: 'text', value: last.value.slice(start, end) }],
    });
    end = start;
  }
  last.value = last.value.slice(0, end);
  words.push({ type: 'element', tagName: 'span', properties: { dataStreamTail: true }, children });
};

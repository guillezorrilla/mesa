import type { Node } from './markdownParts';

// Shade by distance from the tip. Restarting an animation on each delta flashes the entire line.
export const revealTail = () => (tree: Node) => {
  const paragraph = tree.children?.at(-1);
  if (paragraph?.tagName !== 'p') return;
  const words = paragraph.children;
  const last = words?.at(-1);
  if (!words || last?.type !== 'text' || !last.value) return;
  const chunks = last.value.match(/\S+\s*/gu)?.slice(-3);
  if (!chunks) return;
  const start = last.value.slice(0, -chunks.join('').length);
  words.pop();
  if (start) words.push({ type: 'text', value: start });
  const shades = ['motion-safe:opacity-70', 'motion-safe:opacity-80', 'motion-safe:opacity-90'];
  words.push({
    type: 'element',
    tagName: 'span',
    properties: { dataStreamTail: true },
    children: chunks.map((value, index) => ({
      type: 'element',
      tagName: 'span',
      properties: { className: shades[chunks.length - 1 - index] },
      children: [{ type: 'text', value }],
    })),
  });
};

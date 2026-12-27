// Split at paragraph boundaries outside fences. A list with spaced items, a quote,
// or a link definition can bind across that boundary, so keep those together.
export function blocks(text: string, streaming: boolean) {
  const result: { start: number; text: string }[] = [];
  let start = 0,
    offset = 0,
    fence = '',
    joined = false;
  const lines = text.split('\n');
  for (const [i, line] of lines.entries()) {
    const trimmed = line.trim();
    if (fence) {
      if (trimmed.startsWith(fence) && !trimmed.split(fence[0] ?? '').join('')) fence = '';
    } else {
      const marker = /^ {0,3}(`{3,}|~{3,}|\$\$\s*$)/.exec(line)?.[1];
      if (marker) fence = marker.trim();
      if (/^ {0,3}(?:[-*+]\s|\d+[.)]\s|>)/.test(line)) joined = true;
      if (
        !trimmed &&
        lines[i + 1]?.trim() &&
        (!joined || !/^(?:\s|[-*+>] |\d+[.)] )/.test(lines[i + 1] ?? ''))
      ) {
        const part = text.slice(start, offset).trimEnd();
        if (part) result.push({ start, text: part });
        start = offset + line.length + 1;
        joined = false;
      }
    }
    offset += line.length + 1;
  }
  let tail = text.slice(start);
  if (streaming && !fence) tail = completeRows(tail);
  if (/^ {0,3}\[[^\n]+\]:/m.test(text)) return [{ start: 0, text: text.slice(0, start) + tail }];
  if (tail.trim()) result.push({ start, text: tail.trimEnd() });
  return result;
}

function completeRows(tail: string) {
  const lines = tail.split('\n');
  const header = lines[0] ?? '';
  if (!header.includes('|')) return tail;
  const separator = lines[1]?.trim() ?? '';
  const table =
    separator.includes('|') && /^\|?\s*:?-+:?\s*(?:\|\s*:?-+:?\s*)*\|?$/.test(separator);
  if (!table || lines.length < 3) return header.trimStart().startsWith('|') ? '' : tail;
  return tail.slice(0, tail.lastIndexOf('\n') + 1);
}

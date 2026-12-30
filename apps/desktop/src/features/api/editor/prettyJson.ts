// Only whitespace changes. Parsing into JS values would round large IDs and drop duplicate keys.
export const prettyLimit = 256 * 1024;

export function prettyJson(text: string, template = false) {
  // shortcut: leave large payloads raw until formatting can run off the UI thread.
  if (!text || text.length > prettyLimit) return;
  // Check bare template values as stand-ins without resolving credentials or rewriting strings.
  const json = template
    ? text.replace(/"(?:[^"\\]|\\.)*"|\{\{[^{}\r\n]+\}\}/g, (part) =>
        part.startsWith('"') ? part : 'null',
      )
    : text;
  try {
    JSON.parse(json);
  } catch {
    return;
  }
  let depth = 0;
  return text.replace(
    /"(?:[^"\\]|\\.)*"|\{\{[^{}\r\n]+\}\}|\s+|\{\s*\}|\[\s*\]|[{}[\],:]/g,
    (token) => {
      if (token.startsWith('"') || token.startsWith('{{')) return token;
      if (!token.trim()) return '';
      if (token.length > 1) return token.replace(/\s/g, '');
      if (token === ':') return ': ';
      if (token === ']' || token === '}') {
        depth--;
        return `\n${'  '.repeat(Math.min(depth, 32))}${token}`;
      }
      if (token !== ',') depth++;
      return `${token}\n${'  '.repeat(Math.min(depth, 32))}`;
    },
  );
}

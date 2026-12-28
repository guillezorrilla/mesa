// The two channels accepted by Mesa. Keep the release order numeric, including beta.10.
const number = '(0|[1-9][0-9]*)';
const format = new RegExp(`^v${number}\\.${number}\\.${number}(?:-beta\\.${number})?$`);

export function parseTag(tag) {
  const parts = format.exec(tag)?.slice(1).filter(Boolean).map(Number);
  if (!parts || !parts.every(Number.isSafeInteger)) throw Error(`Invalid release tag: ${tag}`);
  return parts;
}

export function compare(a, b) {
  const [x, y, z, n = Infinity] = parseTag(a);
  const [i, j, k, m = Infinity] = parseTag(b);
  return x - i || y - j || z - k || (n === m ? 0 : n - m);
}

export function nextTag(lastStable, latest, bump) {
  const [major, minor, patch] = parseTag(lastStable);
  const beta = parseTag(latest)[3];
  switch (bump) {
    case 'major':
      return `v${major + 1}.0.0`;
    case 'minor':
      return `v${major}.${minor + 1}.0`;
    case 'hotfix':
    case 'patch':
      return `v${major}.${minor}.${patch + 1}`;
    case 'beta':
      return beta === undefined
        ? `v${major}.${minor}.${patch + 1}-beta.1`
        : `${latest.split('-')[0]}-beta.${beta + 1}`;
    default:
      throw Error('usage: pnpm release patch|minor|major|beta|hotfix [--dry-run]');
  }
}

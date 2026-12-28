// One section per version, from the immutable trees on either side of a release.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';

/**
 * Each change file type and its group's heading, in the order the section lists them; core's
 * `release/notes.ts` reads this format back (notes.test.ts holds the two together).
 */
const GROUPS = { added: 'Added', changed: 'Changed', fixed: 'Fixed' };
const FRONT_MATTER = /^---\r?\ntype: *(\S+)\r?\n---\r?\n([\s\S]*)$/;

/** A change file's type and its note as one line; throws naming `path` when it is not one. */
export function changeNote(path, text) {
  const [, type, body] = text.match(FRONT_MATTER) ?? [];
  const note = body?.trim().replace(/\s+/g, ' ');
  if (!Object.hasOwn(GROUPS, type ?? '') || !note)
    throw new Error(
      `${path}: not a change file: front matter "type: added", "changed" or "fixed", then the note (changes/README.md)`,
    );
  return { type, note };
}

export function section(version, date, notes) {
  const body = Object.entries(GROUPS).flatMap(([type, heading]) => {
    const group = notes
      .filter((entry) => entry.type === type)
      .map(({ note, pr }) => `- ${note}${pr ? ` (#${pr})` : ''}`);
    return group.length ? [`### ${heading}\n\n${[...new Set(group)].join('\n')}\n`] : [];
  });
  if (!body.length)
    body.push('### Changed\n\n- No user-facing changes were listed for this release.\n');
  return [`## ${version} - ${date}\n`, ...body].join('\n');
}

export const git = (...args) =>
  execFileSync('git', args, { encoding: 'utf8', maxBuffer: 16 << 20 }).trimEnd();

export function releaseSection(tag, from, sha) {
  const date = new Date(git('show', '-s', '--format=%cI', sha)).toISOString().slice(0, 10);
  const paths = git(
    'diff',
    '--name-only',
    '--no-renames',
    '--diff-filter=A',
    '-z',
    from,
    sha,
    '--',
    ':(glob)changes/*.md',
    ':!changes/README.md',
  )
    .split('\0')
    .filter(Boolean);
  const notes = paths.map((path) => {
    const added = git('log', '-1', '--diff-filter=A', '--format=%s', sha, '--', path);
    const pr = added.match(/\(#(\d+)\)$/)?.[1];
    return { ...changeNote(path, git('show', `${sha}:${path}`)), pr };
  });
  return section(tag.slice(1), date, notes);
}

const versionSection = (version) => (part) => part.startsWith(`## ${version} `);

/** `changelog` with `text` as `version`'s section: in its place when it has one, else first. */
export function withSection(changelog, version, text) {
  const [title, ...parts] = (changelog || '# Changelog\n').split(/^(?=## )/m);
  const at = parts.findIndex(versionSection(version));
  if (at === -1) parts.unshift(text);
  else parts[at] = text;
  return `${[title, ...parts].map((part) => part.trim()).join('\n\n')}\n`;
}

/** `version`'s section in `changelog` without its heading, or '' when it has none. */
export function published(changelog, version) {
  const part = changelog.split(/^(?=## )/m).find(versionSection(version));
  return part ? part.slice(part.indexOf('\n') + 1).trim() : '';
}

if (import.meta.main) {
  const notes = published(readFileSync('CHANGELOG.md', 'utf8'), process.argv[2]);
  if (!notes) throw Error('Missing prepared release notes');
  console.log(notes);
}

import { parseChangelog } from '@mesa/core/browser';
import { describe, expect, it } from 'vitest';
import { changeNote, published, section, withSection } from './notes.mjs';

const note = (type: string, text: string) => `---\ntype: ${type}\n---\n\n${text}\n`;

describe('section', () => {
  it('groups notes as Added, Changed and Fixed, each with its pull request, and leaves empty groups out', () => {
    const text = section('0.1.6', '2026-10-06', [
      { type: 'fixed', note: 'The board keeps its scroll.', pr: '12' },
      { type: 'added', note: 'Recency grouping in the minimap.', pr: '11' },
      { type: 'added', note: 'A note not merged yet.' },
    ]);
    expect(text).toBe(`## 0.1.6 - 2026-10-06

### Added

- Recency grouping in the minimap. (#11)
- A note not merged yet.

### Fixed

- The board keeps its scroll. (#12)
`);
  });

  it('writes a section the core parser reads back, so the two cannot drift', () => {
    const text = section('0.1.6-beta.1', '2026-10-06', [
      { type: 'added', note: 'Recency grouping in the minimap.', pr: '11' },
      { type: 'changed', note: 'The tide table opens faster.', pr: '13' },
      { type: 'fixed', note: 'The board keeps its scroll.' },
    ]);
    expect(parseChangelog(withSection('', '0.1.6-beta.1', text))).toEqual([
      {
        version: '0.1.6-beta.1',
        date: '2026-10-06',
        added: ['Recency grouping in the minimap.'],
        changed: ['The tide table opens faster.'],
        fixed: ['The board keeps its scroll.'],
      },
    ]);
  });
});

describe('change files', () => {
  it('reads the type and the note as one line', () => {
    expect(changeNote('changes/a.md', note('changed', 'The board\nopens faster.'))).toEqual({
      type: 'changed',
      note: 'The board opens faster.',
    });
  });

  it('fails a file with a bad type, or no front matter, naming its path', () => {
    expect(() => changeNote('changes/tide.md', note('feature', 'x'))).toThrow(
      /^changes\/tide\.md: /,
    );
    expect(() => changeNote('changes/kelp.md', 'Just a note.')).toThrow(/^changes\/kelp\.md: /);
    expect(() => changeNote('changes/reef.md', note('added', ''))).toThrow(/^changes\/reef\.md: /);
  });
});

describe('CHANGELOG.md', () => {
  const old = '## 0.1.1 - 2026-10-03\n\n### Fixes\n\n- **app**: old (#2)\n';
  const fresh = '## 0.1.2 - 2026-10-04\n\n### Added\n\n- New. (#3)\n';

  it('adds a section under the title, creating the title when the file is missing', () => {
    expect(withSection('', '0.1.2', fresh)).toBe(`# Changelog\n\n${fresh}`);
    expect(withSection(`# Changelog\n\n${old}`, '0.1.2', fresh)).toBe(
      `# Changelog\n\n${fresh}\n${old}`,
    );
  });

  it('replaces the section of the same version in its place instead of adding another', () => {
    const once = withSection(`# Changelog\n\n${old}`, '0.1.2', fresh);
    const again = fresh.replace('New', 'Newer');
    expect(withSection(once, '0.1.2', again)).toBe(`# Changelog\n\n${again}\n${old}`);
    const older = old.replace('old', 'older');
    expect(withSection(once, '0.1.1', older)).toBe(`# Changelog\n\n${fresh}\n${older}`);
  });

  it("reads a version's section without its heading, or nothing", () => {
    const changelog = `# Changelog\n\n${fresh}\n${old}`;
    expect(published(changelog, '0.1.1')).toBe('### Fixes\n\n- **app**: old (#2)');
    expect(published(changelog, '0.1.1-beta.1')).toBe('');
  });
});

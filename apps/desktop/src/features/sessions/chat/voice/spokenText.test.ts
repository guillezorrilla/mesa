import { expect, test } from 'vitest';
import { spokenText } from './spokenText';

test('code blocks, tables and links are named and not read out', () => {
  const reply = `## Tide **report**

The gauge in \`src/gauge.rs\` reads *low*, see [the chart](https://tides.example.com/a?b=c)
and https://www.harbour.example.org/very/long/path.

\`\`\`sh
rm -rf /tmp/old
\`\`\`

| Day | Height |
| --- | --- |
| Mon | 3 |

- [x] Check the_pier_name
2. Call ![a gull](gull.png)

---`;
  expect(spokenText(reply)).toEqual([
    'Tide report',
    'The gauge in src/gauge.rs reads low, see the chart, a link and a link to harbour.example.org.',
    'Code block.',
    'Table.',
    'Check the_pier_name',
    'Call image: a gull',
  ]);
});

test('a code block that was never closed is named too, and a reply of marks says nothing', () => {
  expect(spokenText('Look:\n```\nsecret = 1')).toEqual(['Look:', 'Code block.']);
  expect(spokenText('---\n\n***')).toEqual([]);
});

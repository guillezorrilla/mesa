import type { PrDetail } from '@mesa/core';
import { PR_CLIS } from '@mesa/core/browser';
import type { ComponentProps } from 'react';
import { diffFiles } from '@/features/git/diff/diffFiles';
import { useCommand } from '@/lib/calls/useCommand';
import type { LinesPlace } from '@/lib/client/projects/prs';
import { lineIn } from '../threads/threadPlace';
import { WritingField } from './WritingField';

/**
 * A comment on a line of the changes since my review: the provider takes one only on what all the
 * changes show, which may not have that line, so it is looked for there before it can be saved.
 */
export function SinceField({
  place,
  ...field
}: ComponentProps<typeof WritingField> & { pr: PrDetail; place: LinesPlace }) {
  const { pr } = field;
  const { path, side, line, from = line } = place;
  const { data, error, busy } = useCommand('prs.diff', { project: pr.project, number: pr.number });
  const rows = diffFiles(data?.rows ?? []).find((file) => file.path === path)?.rows ?? [];
  const isThere = [from, line].every((each) => lineIn({ path, line: each, side }, rows));
  return (
    <WritingField
      {...field}
      // When they cannot be read, the provider says it.
      waits={busy || (!data && !error)}
      refused={
        data && !isThere
          ? `${PR_CLIS[pr.provider].name} takes comments only on what All changes shows, and it does not show ${from === line ? 'this line' : 'all these lines'}.`
          : undefined
      }
    />
  );
}

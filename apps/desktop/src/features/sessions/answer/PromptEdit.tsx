import type { PendingPrompt } from '@mesa/core';
import { Muted } from '@/components/text/Muted';
import { EditPreview } from '../chat/work/EditPreview';

type Edit = NonNullable<Extract<PendingPrompt, { status: 'pending' }>['edit']>;

/** The section scrolls, not the lines in it, so the keys reach it. */
const CHANGES =
  'max-h-72 min-w-0 overflow-auto rounded-md outline-none focus-visible:ring-2 focus-visible:ring-ring/80 [&>pre]:max-h-none [&>pre]:w-fit [&>pre]:min-w-full [&>pre]:overflow-visible';

/** The change a permission prompt asks for, and what its lines do not show. */
export function PromptEdit({ edit }: { edit: Edit }) {
  const shown = edit.hunk.filter((line) => !line.startsWith(' ')).length;
  const cut = edit.added + edit.removed - shown;
  return (
    <>
      {/* biome-ignore lint/a11y/noNoninteractiveTabindex: a long change scrolls with the keys too. */}
      <section aria-label="Changes" tabIndex={0} className={CHANGES}>
        <EditPreview lines={edit.hunk} />
      </section>
      {edit.all && <Muted>Replaces every match in the file.</Muted>}
      {cut > 0 && <Muted>Changed lines not shown: {cut}.</Muted>}
    </>
  );
}

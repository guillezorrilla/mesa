import type { LibraryHost } from '@mesa/core';
import { CopyField } from '@/components/controls/CopyField';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { Muted } from '@/components/text/Muted';

/** The invitation to send, and where its receiver is given access first. */
export function InviteText(props: { link: string; access: string; host: LibraryHost }) {
  const { link, access, host } = props;
  return (
    <div className="grid gap-3">
      <p className="text-sm">
        1. <ExternalLink href={access}>Give them access on {host}</ExternalLink>, to read, or to
        write if they will propose changes.
      </p>
      <p className="text-sm">2. Send them this link. They open it in Mesa.</p>
      <CopyField value={link} testId="library-invitation" />
      <Muted size="xs">
        The link gives no access by itself. Whoever has access can read everything in the library.
      </Muted>
    </div>
  );
}

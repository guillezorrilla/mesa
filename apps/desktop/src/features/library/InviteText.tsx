import { CopyField } from '@/components/CopyField';
import { ExternalLink } from '@/components/ExternalLink';
import { Muted } from '@/components/Muted';

/** The invitation to send, and where its receiver is given access first. */
export function InviteText({ link, access }: { link: string; access: string }) {
  return (
    <div className="grid gap-3">
      <p className="text-sm">
        1. <ExternalLink href={access}>Give them access on GitHub</ExternalLink>, to read, or to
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

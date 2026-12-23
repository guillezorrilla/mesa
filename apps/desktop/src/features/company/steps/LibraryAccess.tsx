import { ExternalLink } from '@/components/ExternalLink';
import { Muted } from '@/components/Muted';
import { useCommand } from '@/lib/useCommand';

/** Where people are let into the library's repository, which no file and no invitation does. */
export function LibraryAccess() {
  const status = useCommand('library.status').data;
  const page = status?.joined ? repositoryPage(status.url) : undefined;
  return (
    <Muted>
      Without it nothing arrives. To get the skills, reading is enough. To suggest a change, people
      need to write.{' '}
      {page && status?.joined && <ExternalLink href={page}>Open it on {status.host}</ExternalLink>}
    </Muted>
  );
}

const repositoryPage = (url: string) =>
  url.startsWith('https://') ? url.replace(/\.git$/, '') : undefined;

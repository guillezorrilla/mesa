import { Fragment } from 'react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { LookAgain } from '../setup/LookAgain';
import { ProjectAccount } from './ProjectAccount';
import { useCode } from './useCode';

/** In Settings: the account each project of a machine uses, and where the access of the accounts is taken back. */
export function MachineAccounts({ name, onClose }: { name: string; onClose: () => void }) {
  const { code, error, looking, look, choose } = useCode(name);
  const hosts = code?.hosts.flatMap((host) => (host.id ? [host] : [])) ?? [];
  const signedIn = hosts.filter(({ state }) => state === 'signed-in');
  const several = signedIn.flatMap(({ accounts, projects }) =>
    accounts.length > 1
      ? projects.filter(({ account }) => account).map((project) => ({ project, accounts }))
      : [],
  );
  return (
    <section aria-label={`Accounts of the projects on ${name}`} className="space-y-3">
      <LookAgain error={error} looking={looking} onLook={() => void look()} />
      {!code && !error && <Working>Looking at the projects of {name}.</Working>}
      {code && several.length === 0 && (
        <Muted>
          {signedIn.length
            ? 'There is one account for each host, and every project uses it.'
            : 'No account is connected there yet. Connect your code does that.'}
        </Muted>
      )}
      {several.map(({ project, accounts }) => (
        <ProjectAccount
          key={project.name}
          project={project}
          accounts={accounts}
          onChoose={choose}
        />
      ))}
      {signedIn.length > 0 && (
        <Muted size="xs">
          Limit or take back the access at{' '}
          {signedIn.map(({ id, name: title, manage }, index) => (
            <Fragment key={id}>
              {index > 0 && ' or '}
              <ExternalLink href={manage}>{title}</ExternalLink>
            </Fragment>
          ))}
          .
        </Muted>
      )}
      <Button size="sm" variant="outline" onClick={onClose}>
        Close
      </Button>
    </section>
  );
}

import type { CodeAccount, CodeProject } from '@mesa/core';
import { startTransition, useActionState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { NativeSelect } from '@/components/ui/native-select';

/** The account a project uses, to change; one that cannot read it is refused, and that is said. */
export function ProjectAccount(props: {
  project: CodeProject;
  accounts: CodeAccount[];
  onChoose: (project: string, account: string) => Promise<string | undefined>;
}) {
  const { project, accounts } = props;
  const [error, choose, choosing] = useActionState(
    (_: string | undefined, account: string) => props.onChoose(project.name, account),
    undefined,
  );
  return (
    <div className="space-y-1">
      <div className="flex items-center justify-between gap-3">
        <div className="min-w-0 text-xs">
          <p className="break-words">{project.name}</p>
          {project.why === 'choose' && (
            <Muted size="xs">More than one account can read it. Choose the one it uses.</Muted>
          )}
        </div>
        <div className="w-44 shrink-0">
          <NativeSelect
            size="sm"
            aria-label={`Account for ${project.name}`}
            value={project.account ?? ''}
            disabled={choosing}
            onChange={({ target }) => startTransition(() => choose(target.value))}
          >
            {!project.account && (
              <option value="" disabled hidden>
                Choose an account
              </option>
            )}
            {accounts.map(({ name }) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
          </NativeSelect>
        </div>
      </div>
      <ErrorLine>{error}</ErrorLine>
    </div>
  );
}

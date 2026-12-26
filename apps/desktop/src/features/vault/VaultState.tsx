import type { Result, VaultStatus } from '@mesa/core';
import { FolderOpen, FolderX, type LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { Notice } from '@/components/status/Notice';
import { RetryState } from '@/components/status/RetryState';

type Failure = Extract<Result<unknown>, { ok: false }>['error'];

/** The vault's state in the middle of the screen it leaves empty. */
function Whole(props: { state: string; children: ReactNode }) {
  return (
    <div data-testid="vault-state" data-state={props.state} className="grid min-h-[50vh]">
      {props.children}
    </div>
  );
}

function Explained(props: {
  state: string;
  icon: LucideIcon;
  title: string;
  children: ReactNode;
  actions?: ReactNode;
}) {
  return (
    <Whole state={props.state}>
      <CenteredState
        icon={props.icon}
        title={props.title}
        message={props.children}
        action={props.actions}
      />
    </Whole>
  );
}

/**
 * Why the vault did not list, and the fix: no folder at the profile's vault path (`not_found`,
 * with the path from `mesa vault status`), or any other failure, such as a path that is a file.
 */
export function VaultUnlisted({
  error,
  status,
  onRetry,
  actions,
}: {
  error: Failure;
  status?: VaultStatus;
  onRetry: () => void;
  actions?: ReactNode;
}) {
  if (error.code === 'not_found' && status) {
    return (
      <Explained
        state="missing"
        icon={FolderX}
        title="Choose a home for your knowledge"
        actions={actions}
      >
        <span className="block break-words">
          The vault folder at {status.path} could not be found.
        </span>
        <span className="mt-1 block">
          Create it {actions ? 'here' : 'in Vault'}, or choose another folder in vault settings.
        </span>
      </Explained>
    );
  }
  return (
    <Whole state="unlisted">
      <RetryState
        title="The vault did not open"
        message={error.message}
        hint={
          error.code === 'invalid_config' &&
          'Choose a vault folder in Settings, under General > Vault.'
        }
        onRetry={onRetry}
        action={actions}
      />
    </Whole>
  );
}

/** A vault folder with nothing in it yet, and how to lay it out. */
export function VaultEmpty({ vault, actions }: { vault: string; actions?: ReactNode }) {
  return (
    <Explained state="empty" icon={FolderOpen} title="Your knowledge starts here" actions={actions}>
      <span className="block">
        Notes, decisions, and session summaries will collect here as you work.
      </span>
      <span className="mt-1 block break-all font-mono text-xs">{vault}</span>
    </Explained>
  );
}

/** A vault without all of Mesa's layout: what it lacks, and that init adds only that. */
export function VaultNotLaidOut({ status, actions }: { status: VaultStatus; actions?: ReactNode }) {
  return (
    <div data-testid="vault-state" data-state="not-laid-out">
      <Notice tone="warning" title="Set up your vault" action={actions}>
        <p>
          Add Mesa's missing folders and notes: {status.missing.join(', ')}. Your existing files are
          kept.
        </p>
      </Notice>
    </div>
  );
}

import { ChevronDown } from 'lucide-react';
import { type ComponentProps, useState } from 'react';
import { PickMenu } from '@/components/controls/PickMenu';
import { useCommand } from '@/lib/calls/useCommand';

type Props = {
  project: string;
  /** None: the project's main checkout. */
  checkout?: string | undefined;
  base: string;
  /** Offered first: the last commit, for a checkout's own changes. */
  head?: boolean;
  onPick: (base: string) => void;
};

const nameOf = (ref: string) => (ref === 'HEAD' ? 'the last commit' : ref);

/**
 * The ref a checkout's changes are compared with, as a menu of its remote branches and its own, or
 * a commit typed; picking one compares with it instead. The branches are read once it is opened.
 */
export function DiffBasePicker(props: Props) {
  const [asked, setAsked] = useState(false);
  if (asked) return <BaseMenu {...props} />;
  return <Trigger base={props.base} onClick={() => setAsked(true)} />;
}

function BaseMenu(props: Props) {
  const branches = useCommand('git.branches', {
    project: props.project,
    ...(props.checkout ? { checkout: props.checkout } : {}),
  });
  const refs = [
    ...new Set([
      ...(props.head ? ['HEAD'] : []),
      props.base,
      ...(branches.data?.default ? [branches.data.default] : []),
      ...(branches.data?.remotes ?? []),
      ...(branches.data?.branches ?? []).map((branch) => branch.name),
    ]),
  ];
  return (
    <PickMenu
      defaultOpen
      label="Compare with"
      search="Search branches, or type a commit"
      typed={(ref) => `Compare with ${ref}`}
      empty={
        branches.error ? `Could not list branches: ${branches.error.message}` : 'No branch matches.'
      }
      items={refs.map((ref) => ({ value: ref, name: nameOf(ref) }))}
      picked={[props.base]}
      onPick={props.onPick}
      trigger={<Trigger base={props.base} />}
    />
  );
}

function Trigger({ base, ...rest }: { base: string } & ComponentProps<'button'>) {
  return (
    <button
      type="button"
      aria-label={`Compare with ${nameOf(base)}`}
      className="inline-flex items-center gap-0.5 rounded px-1 font-mono text-foreground hover:bg-accent"
      {...rest}
    >
      {nameOf(base)}
      <ChevronDown aria-hidden className="size-3 text-muted-foreground" />
    </button>
  );
}

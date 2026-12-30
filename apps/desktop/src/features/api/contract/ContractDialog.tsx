import { CopyField } from '@/components/controls/CopyField';
import { TabLine } from '@/components/controls/TabLine';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { CenteredState } from '@/components/status/CenteredState';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { ChangesPanel } from './ChangesPanel';
import { CheckoutPanel } from './CheckoutPanel';
import { ReferencePanel } from './ReferencePanel';
import { type ContractProps, useContract } from './useContract';

const actions = {
  docs: ['export', 'Export Markdown'],
  requests: ['draft', 'Add as new collection'],
  changes: ['review', 'Refresh review'],
  sdk: ['exportSdk', 'Export JavaScript'],
  cli: ['exportCli', 'Export curl'],
  source: ['review', 'Review changes'],
} as const;

export function ContractDialog(props: ContractProps) {
  const {
    written,
    selected,
    setSelected,
    pending,
    error,
    source,
    setSource,
    review,
    tab,
    setTab,
    back,
    run,
  } = useContract(props);
  const [action, label] = actions[review ? tab : 'source'];
  const empty = review?.operations.length === 0 && tab !== 'changes' && tab !== 'docs';
  const native = Boolean(source.native);
  const disabled =
    pending || !source.repository.trim() || !source.spec.trim() || !source.base.trim() || empty;
  return (
    <ActionDialog
      size="large"
      testId="api-contract"
      title="Review API contract"
      description={
        review ? (
          <span className="break-all">
            <code title={review.base}>{review.base.slice(0, 12)}</code> compared with{' '}
            {review.target ? (
              <code title={review.target}>{review.target.slice(0, 12)}</code>
            ) : (
              'the working tree'
            )}{' '}
            in {source.spec}
          </span>
        ) : (
          'Compare an OpenAPI 3 specification with a local Git revision. Review first, then choose which changes to save.'
        )
      }
      onCancel={() => {
        if (!pending) props.close();
      }}
      cancel="Close"
      kept
      error={error}
      aside={
        review && (
          <Button
            type="button"
            variant="ghost"
            className="transition-none focus-visible:ring-inset active:bg-picked"
            disabled={pending}
            onClick={back}
          >
            Change source
          </Button>
        )
      }
      submit={{ testId: 'api-contract-submit', label: pending ? 'Working...' : label, disabled }}
      onSubmit={() => {
        if (!disabled) run(action);
      }}
    >
      {!review ? (
        <fieldset
          className="grid min-w-0 grid-cols-1 gap-4 text-sm [overflow-wrap:anywhere] sm:grid-cols-2"
          disabled={pending}
        >
          {written && (
            <p role="status" className="col-span-full">
              Saved {written}. Review again to see the changes.
            </p>
          )}
          {(
            [
              ['repository', 'Repository folder', '/Users/me/Projects/fleet'],
              ['spec', 'Specification path', 'spec/openapi.yaml'],
              ['native', 'Native Git v3 folder (optional)', 'postman/collections/Fleet'],
              ['base', 'Compare from', 'main'],
              ['target', 'Compare to', 'Working tree'],
            ] as const
          ).map(([key, name, hint]) => (
            <div
              key={key}
              className={
                key === 'base' || key === 'target'
                  ? 'grid min-w-0 gap-2'
                  : 'col-span-full grid min-w-0 gap-2'
              }
            >
              <Label htmlFor={`contract-${key}`}>{name}</Label>
              <Input
                id={`contract-${key}`}
                className="transition-none focus-visible:bg-panel active:bg-panel disabled:bg-panel"
                value={source[key]}
                placeholder={hint}
                onChange={(e) => setSource({ ...source, [key]: e.target.value })}
              />
            </div>
          ))}
          <p className="col-span-full text-muted-foreground">
            Use a branch, tag or commit. Leave the second revision blank to include uncommitted
            changes.
            {!source.native && props.collection && (
              <> Compare routes with {props.collection.name}.</>
            )}
          </p>
        </fieldset>
      ) : (
        <section
          inert={pending}
          className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-4 text-sm [overflow-wrap:anywhere]"
        >
          <TabLine
            label="Contract review"
            look="pill"
            value={tab}
            onChange={setTab}
            className="min-w-0 overflow-x-auto p-1"
            tabs={[
              ['changes', 'Changes'],
              ['requests', `Requests (${review.operations.length})`],
              ['sdk', 'JavaScript'],
              ['cli', 'curl'],
              ['docs', 'Documentation'],
            ]}
          />
          {review.exported && (
            <div role="status" className="grid gap-2">
              Last file saved in this profile
              <CopyField value={review.exported} />
            </div>
          )}
          {tab === 'changes' && (
            <>
              <ChangesPanel
                selected={selected}
                setSelected={setSelected}
                review={review}
                collection={source.native || props.collection?.name}
                native={native}
                append={() => run('append')}
              />
              <CheckoutPanel key={review.snapshot} review={review} run={run} native={native} />
            </>
          )}
          {empty && <CenteredState message="This revision has no operations to generate." />}
          {!empty && tab === 'requests' && (
            <>
              <p>
                Creates a separate draft with empty headers and bodies. Set{' '}
                <code>{'{{baseUrl}}'}</code> and path variables before sending.
              </p>
              <ul className="divide-y rounded-md border bg-panel text-xs">
                {review.operations.map((route) => (
                  <li key={route} className="px-3 py-2 font-mono">
                    {route}
                    <div className="mt-1 text-muted-foreground">{review.templates[route]}</div>
                  </li>
                ))}
              </ul>
            </>
          )}
          {!empty && (tab === 'sdk' || tab === 'cli') && (
            <>
              <Label htmlFor="contract-sdk">
                {tab === 'sdk' ? 'JavaScript request templates' : 'curl examples'}
              </Label>
              <Textarea
                id="contract-sdk"
                readOnly
                value={review[tab]}
                className="max-h-80 bg-background font-mono text-xs"
              />
            </>
          )}
          {tab === 'docs' && (
            <>
              <p className="text-muted-foreground">
                Check the route names before sharing. Examples use a placeholder host. Exports stay
                in your local profile.
              </p>
              <ReferencePanel docs={review.docs} />
            </>
          )}
        </section>
      )}
    </ActionDialog>
  );
}

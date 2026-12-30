import { CopyField } from '@/components/controls/CopyField';
import { TabLine } from '@/components/controls/TabLine';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { ChangesPanel } from './ChangesPanel';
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
  const disabled =
    pending ||
    !source.repository.trim() ||
    !source.spec.trim() ||
    !source.base.trim() ||
    (action === 'draft' && !review?.operations.length);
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
        <fieldset className="grid grid-cols-2 gap-4 text-sm" disabled={pending}>
          {written && (
            <p role="status" className="col-span-2 break-all">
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
                key !== 'base' && key !== 'target' ? 'col-span-2 grid gap-2' : 'grid gap-2'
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
          <p className="col-span-2 text-muted-foreground">
            Use a branch, tag or commit. Leave the second revision blank to include uncommitted
            changes.
            {!source.native && props.collection && (
              <> Compare routes with {props.collection.name}.</>
            )}
          </p>
        </fieldset>
      ) : (
        <section inert={pending} className="grid min-w-0 gap-4 text-sm [overflow-wrap:anywhere]">
          <TabLine
            label="Contract review"
            look="pill"
            value={tab}
            onChange={setTab}
            className="overflow-x-auto"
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
            <ChangesPanel
              selected={selected}
              setSelected={setSelected}
              review={review}
              collection={source.native || props.collection?.name}
              native={Boolean(source.native)}
              run={run}
            />
          )}
          {tab === 'requests' && (
            <>
              <p>
                Creates a separate draft with empty headers and bodies. Set{' '}
                <code>{'{{baseUrl}}'}</code> and path variables before sending.
              </p>
              <ul className="divide-y rounded-md border bg-panel text-xs">
                {review.operations.map((route) => (
                  <li key={route} className="px-3 py-2 font-mono">
                    {route}
                  </li>
                ))}
                {!review.operations.length && <li className="p-3">No requests to generate.</li>}
              </ul>
            </>
          )}
          {(tab === 'sdk' || tab === 'cli') && (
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

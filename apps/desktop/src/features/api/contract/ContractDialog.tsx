import { useState } from 'react';
import { CopyField } from '@/components/controls/CopyField';
import { TabLine } from '@/components/controls/TabLine';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { CenteredState } from '@/components/status/CenteredState';
import { Button } from '@/components/ui/button';
import { ChangesPanel } from './ChangesPanel';
import { CheckoutPanel } from './CheckoutPanel';
import { GeneratedCode } from './GeneratedCode';
import { ReferencePanel } from './ReferencePanel';
import { RequestsPanel } from './RequestsPanel';
import { SourceFields } from './SourceFields';
import { type ContractProps, useContract } from './useContract';

const actions = {
  docs: ['export', 'Export Markdown'],
  requests: ['draft', 'Add as new collection'],
  changes: ['review', 'Refresh review'],
  sdk: ['exportSdk', 'Export JavaScript'],
  cli: ['exportCli', 'Export curl'],
  source: ['review', 'Review changes'],
} as const;

export function ContractDialog(props: ContractProps & { importSpec: () => void }) {
  const [find, setFind] = useState('');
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
      title="API specs"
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
        <Button
          type="button"
          variant="ghost"
          className="transition-none focus-visible:ring-inset active:bg-picked"
          disabled={pending}
          onClick={review ? back : props.importSpec}
        >
          {review ? 'Change source' : 'Import a specification'}
        </Button>
      }
      submit={{ testId: 'api-contract-submit', label: pending ? 'Working...' : label, disabled }}
      onSubmit={() => {
        if (!disabled) run(action);
      }}
    >
      {!review ? (
        <SourceFields
          source={source}
          setSource={setSource}
          written={written}
          pending={pending}
          collection={props.collection?.name}
        />
      ) : (
        <section
          inert={pending}
          className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-4 text-sm [overflow-wrap:anywhere]"
        >
          <TabLine
            label="Contract review"
            look="pill"
            value={tab}
            onChange={(next) => {
              setFind('');
              setTab(next);
            }}
            className="min-w-0 overflow-x-auto border-b p-1 [&_button]:text-[13px]"
            tabs={[
              ['changes', 'Changes'],
              ['requests', `Requests ${review.operations.length}`],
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
            <RequestsPanel
              review={review}
              open={(route) => {
                setFind(route);
                setTab('docs');
              }}
            />
          )}
          {!empty && tab === 'sdk' && (
            <GeneratedCode
              title="JavaScript request templates"
              language="javascript"
              code={review.sdk}
            />
          )}
          {!empty && tab === 'cli' && (
            <GeneratedCode title="curl examples" language="bash" code={review.cli} />
          )}
          {tab === 'docs' && (
            <>
              <div className="flex flex-wrap items-center gap-2">
                <p className="min-w-48 flex-1 text-muted-foreground">
                  Check the brand, routes and fields before sharing. Examples use synthetic values.
                  Both formats include every operation and stay in your local profile.
                </p>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  disabled={pending}
                  onClick={() => run('exportHtml')}
                >
                  Export HTML
                </Button>
              </div>
              <ReferencePanel docs={review.docs} find={find} />
            </>
          )}
        </section>
      )}
    </ActionDialog>
  );
}

import type { VaultLink, VaultRead } from '@mesa/core';
import { BookMarked, ExternalLink, EyeOff, History } from 'lucide-react';
import { type ReactNode, Suspense } from 'react';
import { RetryState } from '@/components/status/RetryState';
import { WorkingState } from '@/components/status/WorkingState';
import { Muted } from '@/components/text/Muted';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Table, TableBody, TableCell, TableHead, TableRow } from '@/components/ui/table';
import { ImageCanvas } from '@/features/files/viewer/lazyViewers';
import { fromBase64 } from '@/lib/bridge/bytes';
import { useOptional } from '@/lib/calls/useCommand';
import { ProposeOwnNote } from '../company/ProposeOwnNote';
import { explain, NoteMarkdown } from '../NoteMarkdown';
import { useOpenInObsidian } from '../obsidian/useOpenInObsidian';
import { SourceExcerpt } from '../SourceExcerpt';
import { useVaultRefresh } from '../useVaultLook';
import { CaptureSource } from './CaptureSource';
import { CiteSourceDialog } from './CiteSourceDialog';

type Select = (path: string) => void;

/** Every broken and ambiguous link, why, and an ambiguous one's candidates to pick from. */
function LinkProblems(props: { links: readonly VaultLink[]; onSelect: Select }) {
  const problems = props.links.filter((link) => link.status !== 'resolved');
  if (!problems.length) return null;
  return (
    <section data-testid="vault-link-problems" aria-label="Unresolved links" className="space-y-1">
      <h4 className="text-sm font-medium">Unresolved links</h4>
      <ul className="space-y-1 text-xs">
        {problems.map((link) => (
          <li
            key={link.start}
            data-status={link.status}
            className="flex flex-wrap items-center gap-1"
          >
            <code className="font-mono">{link.text}</code>
            <span className="text-muted-foreground">
              is {link.status}: {explain(link)}.
            </span>
            {link.status === 'ambiguous' &&
              link.candidates.map((path) => (
                <Button key={path} size="sm" variant="link" onClick={() => props.onSelect(path)}>
                  {path}
                </Button>
              ))}
          </li>
        ))}
      </ul>
    </section>
  );
}

/** A property's value as text: a list joined, anything not a string as JSON. */
const shown = (value: unknown): string =>
  Array.isArray(value)
    ? value.map(shown).join(', ')
    : typeof value === 'string'
      ? value
      : JSON.stringify(value);

function Properties({
  frontmatter,
  cited,
}: {
  frontmatter: Record<string, unknown>;
  cited: boolean;
}) {
  const entries = Object.entries(frontmatter).filter(([key]) => !cited || key !== 'citations');
  if (!entries.length) return <Muted size="xs">No properties.</Muted>;
  return (
    <Table data-testid="vault-properties" aria-label="Properties">
      <TableBody>
        {entries.map(([key, value]) => (
          <TableRow key={key}>
            <TableHead
              scope="row"
              className="h-auto w-1/3 py-1.5 font-normal text-muted-foreground"
            >
              {key}
            </TableHead>
            <TableCell className="whitespace-normal break-all py-1.5 font-mono text-xs">
              {shown(value)}
            </TableCell>
          </TableRow>
        ))}
      </TableBody>
    </Table>
  );
}

function OpenInObsidian({ path }: { path: string }) {
  const { openNote } = useOpenInObsidian();
  return (
    <Button
      size="sm"
      variant="outline"
      className="transition-colors"
      onClick={() => void openNote(path)}
    >
      <ExternalLink aria-hidden /> Open in Obsidian
    </Button>
  );
}

/** Says what Mesa does not show of an item, and opens the exact item in Obsidian. */
function NoPreview({ path, why }: { path: string; why: string }) {
  return (
    <Alert data-testid="vault-no-preview">
      <EyeOff aria-hidden />
      <AlertTitle>Preview not available</AlertTitle>
      <AlertDescription className="space-y-2">
        <p>{why}.</p>
        <OpenInObsidian path={path} />
      </AlertDescription>
    </Alert>
  );
}

function Backlinks(props: { paths: readonly string[]; onSelect: Select }) {
  return (
    <section data-testid="vault-backlinks" aria-label="Backlinks" className="space-y-1">
      <h4 className="text-sm font-medium">Backlinks</h4>
      {props.paths.length ? (
        <ul className="space-y-0.5">
          {props.paths.map((path) => (
            <li key={path}>
              <button
                type="button"
                title={path}
                className="max-w-full truncate text-left text-xs text-primary underline underline-offset-2 hover:text-primary/80 focus-visible:ring-2 focus-visible:ring-ring"
                onClick={() => props.onSelect(path)}
              >
                {path}
              </button>
            </li>
          ))}
        </ul>
      ) : (
        <Muted size="xs">No note links here.</Muted>
      )}
    </section>
  );
}

/** Says that a newer decision replaced this one, and selects it. */
function Superseded({ by, onSelect }: { by: string; onSelect: Select }) {
  return (
    <Alert role="status" data-testid="vault-superseded">
      <History aria-hidden />
      <AlertTitle>A newer decision replaced this one</AlertTitle>
      <AlertDescription>
        <button
          type="button"
          className="break-all text-left font-mono text-xs text-primary underline underline-offset-2 hover:text-primary/80"
          onClick={() => onSelect(by)}
        >
          {by}
        </button>
      </AlertDescription>
    </Alert>
  );
}

function Preview({
  read,
  onSelect,
  refresh,
}: {
  read: VaultRead;
  onSelect: Select;
  refresh: () => Promise<void>;
}) {
  if (read.preview === 'markdown') {
    return (
      <>
        <div className="flex flex-wrap gap-2">
          <OpenInObsidian path={read.path} />
          {read.evidence?.canCite && read.project && (
            <CiteSourceDialog
              key={read.path}
              version={read.evidence.version}
              project={read.project}
              path={read.path}
              refresh={refresh}
            />
          )}
          <ProposeOwnNote path={read.path} />
        </div>
        {read.captureVersion && (
          <CaptureSource
            key={JSON.stringify([read.path, read.captureVersion])}
            path={read.path}
            version={read.captureVersion}
          />
        )}
        <NoteMarkdown
          body={read.body}
          links={read.links}
          onSelect={onSelect}
          testId="vault-markdown"
        />
        {!!read.evidence?.sources.length && (
          <section className="space-y-3 border-t pt-4">
            <h3 className="flex items-center gap-2 text-sm font-semibold">
              <BookMarked aria-hidden className="size-4" />
              Cited passages
            </h3>
            <div className="divide-y rounded-md bg-panel px-4">
              {read.evidence.sources.map((source, i) => (
                <div
                  key={source ? `${source.snapshot}#${source.paragraph}` : `missing-${i + 1}`}
                  className="py-4"
                >
                  <SourceExcerpt source={source} onSelect={onSelect} />
                </div>
              ))}
            </div>
          </section>
        )}
        {read.evidence ? (
          <details className="border-t pt-3">
            <summary className="cursor-pointer rounded-sm text-sm text-muted-foreground focus-visible:ring-2 focus-visible:ring-ring">
              Properties
            </summary>
            <Properties frontmatter={read.frontmatter} cited={!!read.evidence.sources.length} />
          </details>
        ) : (
          <Properties frontmatter={read.frontmatter} cited={false} />
        )}
        <LinkProblems links={read.links} onSelect={onSelect} />
      </>
    );
  }
  if (read.preview === 'canvas') {
    return (
      <>
        <NoPreview path={read.path} why="Mesa shows a canvas's text, not its layout" />
        <p data-testid="vault-canvas" className="text-sm">
          {read.nodes} {read.nodes === 1 ? 'node' : 'nodes'}, {read.edges}{' '}
          {read.edges === 1 ? 'edge' : 'edges'}
        </p>
        <ul className="space-y-2">
          {read.texts.map((text, i) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: Text nodes are immutable text with no child state.
            <li key={i} className="whitespace-pre-wrap rounded-md border p-2 text-xs">
              {text}
            </li>
          ))}
        </ul>
      </>
    );
  }
  if (read.preview === 'base') {
    return (
      <>
        <NoPreview path={read.path} why="Mesa shows a base's YAML, not its views" />
        {read.views && (
          <p data-testid="vault-base-views" className="text-sm">
            Views: {read.views.join(', ')}
          </p>
        )}
        <pre className="overflow-auto rounded-md bg-muted p-3 font-mono text-xs">{read.yaml}</pre>
      </>
    );
  }
  if (read.preview === 'image')
    return (
      <div className="flex h-[70vh] flex-col rounded-md border">
        <Suspense>
          <ImageCanvas
            name={read.path}
            image={{ type: read.type, bytes: read.bytes }}
            size={fromBase64(read.bytes).length}
          >
            <OpenInObsidian path={read.path} />
          </ImageCanvas>
        </Suspense>
      </div>
    );
  return <NoPreview path={read.path} why={read.reason} />;
}

/**
 * The selected item as `mesa vault read` shows it: a note's properties, Markdown, and links, or
 * what Mesa shows of any other kind, then its backlinks. A link or backlink selects its item.
 * Each new look at the vault (`looks`, the screen's count) reads it again unless a read still
 * runs, so an edit made outside Mesa shows in place.
 */
export function VaultReader(props: {
  path: string;
  looks: number;
  onSelect: Select;
  /** What shows in place of one line while nothing is at the path. */
  missing?: ReactNode;
}) {
  const { path, looks, onSelect } = props;
  const { data: read, error, busy, refresh } = useOptional('vault.read', { path });
  useVaultRefresh(looks, busy, refresh);
  if (error?.code === 'not_found')
    return props.missing ?? <Muted role="status">Nothing at {path} yet.</Muted>;
  if (error)
    return (
      <RetryState title={`${path} could not be read`} message={error.message} onRetry={refresh} />
    );
  if (!read) return <WorkingState>Reading {path}</WorkingState>;
  return (
    <div data-testid="vault-reader" className="min-w-0 space-y-4">
      {read.supersededBy && <Superseded by={read.supersededBy} onSelect={onSelect} />}
      <Preview read={read} onSelect={onSelect} refresh={refresh} />
      <Backlinks paths={read.backlinks} onSelect={onSelect} />
    </div>
  );
}

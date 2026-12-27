import type { SiteMode } from '@mesa/core';
import { measuredText, shortAgo } from '@mesa/core/browser';
import { TextLink } from '@/components/controls/TextLink';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Switch } from '@/components/ui/switch';
import { useOpenSettings } from '@/features/settings/useOpenSettings';
import { useNow } from '@/lib/time/useNow';
import { useSessionDecisions } from './useSessionDecisions';

const MODE: Record<SiteMode, string> = {
  automatic: 'Automatic',
  'on-demand': 'On demand',
  off: 'Off',
};

const seconds = (ms: number) => `${ms / 1000} s`;

/**
 * One session's decision assistance (ADR-0019): each site's mode and what it measured against
 * Mesa's gates, a switch that turns it off for this session, its deadlines and ready answers, its
 * recent use with why a call gave no answer, and a preview of its scoped context; with no model,
 * Set up opens Settings on Smarter decisions. Read when the details open; advice here never acts
 * on the session.
 */
export function DecisionAssistancePanel(props: { session: string }) {
  const now = useNow();
  const { status, error, preview, acting, setOn, showPreview, source, toggleSource } =
    useSessionDecisions(props.session);
  const openSettings = useOpenSettings();

  if (error) return <ErrorLine className="text-xs">{error}</ErrorLine>;
  if (!status) return <Muted size="xs">Reading decision assistance...</Muted>;
  const noModel = status.model === 'none';
  return (
    <div data-testid="session-decisions" className="grid gap-2 text-xs">
      <div className="flex items-center justify-between gap-2">
        <span className="flex items-center gap-2">
          {noModel ? 'Off: no Decision model' : `Model ${status.model}`}
          {noModel && openSettings && (
            <Button
              size="xs"
              variant="link"
              className="h-auto p-0 text-xs"
              onClick={() => openSettings('decisions')}
            >
              Set up
            </Button>
          )}
        </span>
        <Switch
          aria-label="Decision assistance for this session"
          checked={!status.off}
          disabled={acting}
          onCheckedChange={setOn}
        />
      </div>
      <Muted size="xs">
        Approved Impact lessons are {status.off ? 'off' : 'on'} for this session. They can match
        prompts without a model.
      </Muted>
      <ul className="grid gap-1">
        {status.sites.map((s) => (
          <li key={s.site} className="grid gap-0.5">
            <span className="flex items-center justify-between gap-2">
              <span className="font-mono">{s.site}</span>
              <Badge
                variant="outline"
                title={s.acceptAt === undefined ? undefined : `Accepts at margin ${s.acceptAt}`}
              >
                {MODE[s.mode]}
                {s.experimental ? ' (experimental)' : ''}
              </Badge>
            </span>
            {s.measured && <Muted size="xs">{measuredText(s.measured)}</Muted>}
          </li>
        ))}
      </ul>
      <Muted size="xs">
        Deadlines {seconds(status.deadlines.automatic)} per turn,{' '}
        {seconds(status.deadlines['on-demand'])} on demand. {status.ready} ready answers, reused
        until a source changes. Advice never acts, approves or marks work complete.
      </Muted>
      {status.use.length ? (
        <ul data-testid="session-decision-use" className="grid gap-0.5">
          {status.use.slice(0, 5).map((u) => (
            <li key={`${u.at}-${u.site}-${u.status}`} title={u.reason}>
              {shortAgo(u.at, now)} {u.site} {u.status}
              {u.cached ? ', ready answer' : `, ${u.latencyMs} ms`}
              {u.status === 'unavailable' && u.reason ? `: ${u.reason}` : ''}
            </li>
          ))}
        </ul>
      ) : (
        <Muted size="xs">No decision use yet.</Muted>
      )}
      <div className="grid gap-1">
        {!noModel && !status.off && (
          <Button size="sm" variant="outline" disabled={acting} onClick={() => showPreview()}>
            Preview context
          </Button>
        )}
        <form
          className="flex gap-1"
          onSubmit={(event) => {
            event.preventDefault();
            const query = String(new FormData(event.currentTarget).get('query') ?? '').trim();
            if (query && !acting) showPreview(query);
          }}
        >
          <Input
            size="sm"
            aria-label="Test local recall"
            name="query"
            placeholder="Try a question or phrase"
            maxLength={300}
            required
            disabled={acting}
          />
          <Button type="submit" size="sm" variant="outline" disabled={acting}>
            Test recall
          </Button>
        </form>
        <Muted size="xs">
          Checks local words and related terms when available. No network request or feedback.
        </Muted>
        {preview?.error && <ErrorLine>{preview.error}</ErrorLine>}
        {preview?.context && (
          <div data-testid="session-context-preview" className="grid gap-1">
            <p className="wrap-anywhere font-medium">{preview.context.query}</p>
            <p className="wrap-anywhere">{preview.context.advice}</p>
            <ol className="grid gap-2">
              {preview.context.sources.map((s) => {
                const path = s.id.slice('note:'.length);
                if (!s.line || !s.bodyLine || !s.modified || !s.shared) {
                  return (
                    <li key={s.id} className="wrap-anywhere">
                      <code>{s.id}</code>
                      <p>{s.excerpt}</p>
                    </li>
                  );
                }
                const citation = `${path}:${s.line}`;
                const open = source?.item === s;
                const bodyLine = s.bodyLine;
                return (
                  <li key={s.id} className="grid gap-1 wrap-anywhere border-l-2 pl-2">
                    <TextLink
                      href={citation}
                      aria-expanded={open}
                      disabled={acting}
                      onOpen={() => toggleSource(s, path, bodyLine)}
                    >
                      <span className="font-mono">{citation}</span>
                    </TextLink>
                    <Muted size="xs">
                      Updated {s.modified.slice(0, 10)} · Matches {s.shared.join(', ')}
                      {s.related && <> · Related {s.related}</>}
                    </Muted>
                    {open ? <CitedLine lines={source.lines} /> : <p>{s.excerpt}</p>}
                  </li>
                );
              })}
            </ol>
          </div>
        )}
      </div>
    </div>
  );
}

function CitedLine({ lines: [before, line, after] }: { lines: string[] }) {
  return (
    <blockquote className="whitespace-pre-wrap">
      {before && (
        <Muted size="xs">
          <span>{before}</span>
        </Muted>
      )}
      <mark className="bg-accent text-accent-foreground">{line}</mark>
      {after && (
        <Muted size="xs">
          <span>{after}</span>
        </Muted>
      )}
    </blockquote>
  );
}

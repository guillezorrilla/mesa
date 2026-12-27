import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useCaptureSource } from './useCaptureSource';

export function CaptureSource({ path, version }: { path: string; version: string }) {
  const { source, error, busy, toggle } = useCaptureSource(path, version);
  return (
    <div className="space-y-2">
      <Button variant="outline" size="sm" aria-expanded={!!source} onClick={toggle} disabled={busy}>
        {busy ? 'Checking conversation...' : source ? 'Hide excerpt' : 'Show conversation excerpt'}
      </Button>
      <ErrorLine>{error}</ErrorLine>
      {source && (
        <div className="space-y-1">
          <Muted>
            Session {source.session} · Matches {source.matched.join(', ')}
          </Muted>
          <blockquote className="border-l-2 pl-3 text-sm [overflow-wrap:anywhere]">
            {source.excerpt}
          </blockquote>
        </div>
      )}
    </div>
  );
}

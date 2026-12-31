import type { ReactNode } from 'react';
import { CopyField } from '@/components/controls/CopyField';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { Button } from '@/components/ui/button';
import type { LocalKind, LocalView } from './localServer';

/** Where a local server listens, what went wrong, and the button that starts or stops it. */
export function ServerBar({
  server,
  start,
  disabled,
  children,
}: {
  server: Pick<LocalView<LocalKind>, 'state' | 'url' | 'error'> & { stop: () => void };
  start: string;
  disabled?: boolean;
  children?: ReactNode;
}) {
  const stopped = server.state === 'stopped';
  return (
    <>
      {server.url && (
        <div className="grid gap-1">
          <span className="font-medium">Address on this Mac</span>
          <CopyField value={server.url} testId="api-local-url" />
        </div>
      )}
      <ErrorLine>{server.error}</ErrorLine>
      <div className="flex flex-wrap items-center gap-2">
        {/* Keyed, or a Stop that ends at once turns into the submit button under the same click. */}
        {stopped ? (
          <Button key="start" type="submit" size="sm" disabled={disabled}>
            {start}
          </Button>
        ) : (
          <Button
            key="stop"
            type="button"
            size="sm"
            variant="outline"
            disabled={server.state === 'stopping'}
            onClick={server.stop}
          >
            Stop
          </Button>
        )}
        {children}
        {server.state === 'starting' && <Working>Starting...</Working>}
        {server.state === 'stopping' && <Working>Stopping...</Working>}
      </div>
    </>
  );
}

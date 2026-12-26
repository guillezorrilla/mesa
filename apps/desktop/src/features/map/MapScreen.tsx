import { MAP_PATH } from '@mesa/core/browser';
import { Map as MapIcon } from 'lucide-react';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import { PageHeader } from '@/components/layout/PageHeader';
import { CenteredState } from '@/components/status/CenteredState';
import { RetryState } from '@/components/status/RetryState';
import { useToast } from '@/components/status/Toast';
import { WorkingState } from '@/components/status/WorkingState';
import { Button } from '@/components/ui/button';
import { useOpenInObsidian } from '@/features/vault/obsidian/useOpenInObsidian';
import { useVaultLook, useVaultRefresh, type VaultLook } from '@/features/vault/useVaultLook';
import { VaultUnlisted } from '@/features/vault/VaultState';
import { useCall, useOptional } from '@/lib/calls/useCommand';
import { CanvasView } from './CanvasView';

/** The room of the map, for what shows in its place. */
const Room = ({ children }: { children: ReactNode }) => (
  <div className="grid min-h-[50vh]">{children}</div>
);

function NoMap({ update }: { update: ReactNode }) {
  return (
    <Room>
      <CenteredState
        icon={MapIcon}
        title="No map yet"
        message="Mesa draws your saved projects and sessions as one picture."
        action={update}
      />
    </Room>
  );
}

function SavedMap(props: {
  looks: number;
  /** Update map, for where there is none to show. */
  update: ReactNode;
  onSession: (id: string) => void;
  onVaultItem: (path: string) => void;
}) {
  const read = useOptional('vault.read', { path: MAP_PATH });
  useVaultRefresh(props.looks, read.busy, read.refresh);
  if (read.error?.code === 'not_found') return <NoMap update={props.update} />;
  if (read.error)
    return (
      <Room>
        <RetryState
          title="The map could not be read"
          message={read.error.message}
          onRetry={read.refresh}
        />
      </Room>
    );
  if (!read.data)
    return (
      <Room>
        <WorkingState>Reading the map</WorkingState>
      </Room>
    );
  if (read.data.preview !== 'canvas' || !read.data.canvas) {
    return (
      <Room>
        <CenteredState
          alert
          title="The map cannot be shown"
          message={
            read.data.preview === 'unsupported'
              ? read.data.reason
              : 'It has invalid Canvas geometry or references.'
          }
          action={props.update}
        />
      </Room>
    );
  }
  if (!read.data.canvas.nodes.length) return <NoMap update={props.update} />;
  return (
    <CanvasView
      canvas={read.data.canvas}
      onSession={props.onSession}
      onVaultItem={props.onVaultItem}
    />
  );
}

/** The saved model and its actions share the listed vault's existing remount lifetime. */
function MapContent(props: {
  look: VaultLook;
  onSession: (id: string) => void;
  onVaultItem: (path: string) => void;
}) {
  const { look } = props;
  const call = useCall();
  const { openNote } = useOpenInObsidian();
  const toast = useToast();
  const [updating, setUpdating] = useState(false);
  const active = useRef(true);
  useEffect(() => {
    active.current = true;
    return () => {
      active.current = false;
    };
  }, []);
  const update = async () => {
    setUpdating(true);
    const result = await call('map.update', {});
    if (!active.current) return;
    if (result.ok) await look.refresh();
    else toast(result.error.message);
    if (active.current) setUpdating(false);
  };
  // The header has the filled one.
  const again = (
    <Button size="sm" variant="outline" disabled={updating} onClick={() => void update()}>
      {updating ? 'Updating...' : 'Update map'}
    </Button>
  );
  return (
    <>
      <PageHeader
        title="Map"
        description="Saved projects and sessions. Update replaces personal map edits without recording history."
      >
        <Button disabled={updating} onClick={() => void update()}>
          {updating ? 'Updating...' : 'Update map'}
        </Button>
        <Button variant="outline" onClick={() => void openNote(MAP_PATH)}>
          Open in Obsidian
        </Button>
      </PageHeader>
      {look.list.ok && !look.list.data.items.some((item) => item.path === MAP_PATH) ? (
        <NoMap update={again} />
      ) : (
        <SavedMap
          looks={look.count}
          update={again}
          onSession={props.onSession}
          onVaultItem={props.onVaultItem}
        />
      )}
    </>
  );
}

/** Reads the saved map; regeneration is an explicit user action, never a screen mount or refresh. */
export function MapScreen(props: {
  onSession: (id: string) => void;
  onVaultItem: (path: string) => void;
}) {
  const look = useVaultLook();
  return (
    <section data-testid="map-screen" className="space-y-4">
      {look?.list.ok ? (
        <MapContent key={look.list.data.vault} look={look} {...props} />
      ) : (
        <>
          <PageHeader
            title="Map"
            description="Saved projects and sessions. Update replaces personal map edits without recording history."
          >
            <Button disabled>Update map</Button>
            <Button variant="outline" disabled>
              Open in Obsidian
            </Button>
          </PageHeader>
          {!look ? (
            <Room>
              <WorkingState>Reading the vault</WorkingState>
            </Room>
          ) : !look.list.ok ? (
            <VaultUnlisted error={look.list.error} status={look.status} onRetry={look.refresh} />
          ) : null}
        </>
      )}
    </section>
  );
}

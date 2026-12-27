import type { BasesWritten, VaultInventory, VaultStatus } from '@mesa/core';
import { ExternalLink, FolderPlus, Settings2, Table2 } from 'lucide-react';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import { PageHeader } from '@/components/layout/PageHeader';
import { useToast, warningOf } from '@/components/status/Toast';
import { WorkingState } from '@/components/status/WorkingState';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useProjectFilter } from '@/features/projects/filter/useProjectFilter';
import { useAct } from '@/lib/calls/useAct';
import { CommandScope, useCall, useRun } from '@/lib/calls/useCommand';
import { useNavigate } from '@/lib/window/useNavigate';
import { VaultBrowser } from './browse/VaultBrowser';
import { useOpenInObsidian } from './obsidian/useOpenInObsidian';
import { ProjectKnowledge } from './overview/ProjectKnowledge';
import { VaultHealthPanel } from './upkeep/VaultHealthPanel';
import { VaultTidyPanel } from './upkeep/VaultTidyPanel';
import { useVaultLook } from './useVaultLook';
import { VaultEmpty, VaultNotLaidOut, VaultUnlisted } from './VaultState';

/** The listed vault's browser and Bases action share the existing remount boundary. */
function VaultContent(props: {
  inventory: VaultInventory;
  looks: number;
  refresh: () => Promise<void>;
  status?: VaultStatus;
  query: string;
  path?: string;
  opened?: { project?: string };
  actions: ReactNode;
  setup: ReactNode;
}) {
  const { inventory, status } = props;
  const call = useCall();
  const toast = useToast();
  const [writing, setWriting] = useState(false);
  const [bases, setBases] = useState<BasesWritten>();
  const [selected, setSelected] = useState(props.path);
  const [project, setProject] = useProjectFilter(props.opened);
  const navigate = useNavigate();
  const browser = useRef<HTMLDivElement>(null);
  const active = useRef(true);
  useEffect(() => {
    active.current = true;
    return () => {
      active.current = false;
    };
  }, []);
  const openItem = (path: string) => {
    setSelected(path);
    browser.current?.scrollIntoView({ block: 'start' });
  };
  const writeBases = async () => {
    setWriting(true);
    const result = await call('vault.bases');
    if (!active.current) return;
    setWriting(false);
    if (result.ok) setBases(result.data);
    else {
      setBases(undefined);
      toast(result.error.message);
    }
  };
  return (
    <>
      <PageHeader
        title="Vault"
        description={`${inventory.total} ${inventory.total === 1 ? 'item' : 'items'} in ${inventory.vault}`}
      >
        {props.actions}
        <Button variant="outline" disabled={writing} onClick={() => void writeBases()}>
          <Table2 aria-hidden className="size-4" /> Write Bases views
        </Button>
      </PageHeader>
      {bases && (
        <Muted role="status">
          Bases: wrote {bases.written.length}, kept {bases.kept.length}.
        </Muted>
      )}
      {project && (
        <ProjectKnowledge
          key={project}
          project={project}
          onItem={openItem}
          onImport={navigate && (() => navigate({ kind: 'project', name: project, tab: 'import' }))}
        />
      )}
      <VaultHealthPanel onSelect={setSelected} />
      <VaultTidyPanel
        cited={inventory.items.some(
          (item) => item.hasCitations && (!project || item.project === project),
        )}
        project={project}
        onSelect={openItem}
        onMoved={props.refresh}
      />
      {inventory.total === 0 ? (
        <VaultEmpty
          vault={inventory.vault}
          actions={status && !status.ok ? props.setup : undefined}
        />
      ) : (
        <>
          {status && !status.ok && <VaultNotLaidOut status={status} actions={props.setup} />}
          <div ref={browser}>
            <VaultBrowser
              inventory={inventory}
              looks={props.looks}
              query={props.query}
              project={project}
              onProject={setProject}
              selected={selected}
              onSelect={setSelected}
            />
          </div>
        </>
      )}
    </>
  );
}

/**
 * Every item in the active profile's vault (`mesa vault list`), kept current (useVaultLook), in
 * the browser, over one project's knowledge when it is narrowed to one; or why there are none, with
 * the fix. The browser is the listed vault's: when the
 * profile's vault changes, its filters, search, selection and Bases feedback start over.
 */
export function VaultScreen({
  query = '',
  path,
  opened,
  onSettings,
}: {
  query?: string;
  path?: string;
  /** The view that opened it, on one project when it names one. */
  opened?: { project?: string };
  onSettings?: () => void;
}) {
  const look = useVaultLook();
  const run = useRun();
  const { openVault } = useOpenInObsidian();
  const { acting, act } = useAct();
  const setup = (
    <Button
      size="sm"
      disabled={acting}
      onClick={() =>
        void act(async () => {
          if (!(await run('vault.init'))) return undefined;
          await look?.refresh();
          return undefined;
        })
      }
    >
      <FolderPlus aria-hidden /> Set up vault
    </Button>
  );
  const settings = onSettings && (
    <Button variant="ghost" onClick={onSettings}>
      <Settings2 aria-hidden /> Vault settings
    </Button>
  );
  const actions = (
    <>
      {settings}
      <Button
        data-testid="open-vault"
        variant="outline"
        disabled={acting || !look?.list.ok}
        onClick={() => void act(async () => warningOf(await openVault()))}
      >
        <ExternalLink aria-hidden /> Open in Obsidian
      </Button>
    </>
  );
  return (
    <section data-testid="vault-panel" className="space-y-4">
      {look?.list.ok ? (
        <CommandScope value={look.list.data.vault}>
          <VaultContent
            key={JSON.stringify([look.list.data.vault, query, path])}
            inventory={look.list.data}
            looks={look.count}
            refresh={look.refresh}
            status={look.status}
            query={query}
            path={path}
            opened={opened}
            actions={actions}
            setup={setup}
          />
        </CommandScope>
      ) : (
        <>
          <PageHeader title="Vault" description="Every item in this profile's vault.">
            {actions}
            <Button variant="outline" disabled>
              <Table2 aria-hidden className="size-4" /> Write Bases views
            </Button>
          </PageHeader>
          {!look ? (
            <div className="grid min-h-[50vh]">
              <WorkingState>Reading the vault</WorkingState>
            </div>
          ) : !look.list.ok ? (
            <VaultUnlisted
              error={look.list.error}
              status={look.status}
              onRetry={look.refresh}
              actions={
                <>
                  {look.list.error.code === 'not_found' && look.status && setup}
                  {onSettings && (
                    <Button size="sm" variant="outline" onClick={onSettings}>
                      <Settings2 aria-hidden /> Vault settings
                    </Button>
                  )}
                </>
              }
            />
          ) : null}
        </>
      )}
    </section>
  );
}

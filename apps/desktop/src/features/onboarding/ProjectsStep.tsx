import { counted } from '@mesa/core/browser';
import { FolderPlus } from 'lucide-react';
import { useState } from 'react';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';
import { DiscoveredProjectRow } from '@/features/projects/discovery/DiscoveredProjectRow';
import { DiscoveryProgressPanel } from '@/features/projects/discovery/DiscoveryProgressPanel';
import {
  listedIds,
  useDiscoveryAdoption,
} from '@/features/projects/discovery/useDiscoveryAdoption';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';

/** How many of the folders used most are ticked to start with. */
const TICKED = 3;

/**
 * The projects Mesa starts with (CONTEXT.md, First-run discovery): the folders Claude Code or
 * Codex ran in, most conversations first and the top three ticked, plus any folder picked. Add
 * takes in the ticked ones, with their past conversations when that is ticked, and completes
 * discovery, so its dialog never opens on its own.
 */
export function ProjectsStep(props: {
  /** Projects already registered: with one, nothing has to be ticked. */
  registered: number;
  onRegistered: () => Promise<void>;
  onNext: () => void;
}) {
  const found = useCommand('sessions.discover');
  const { pickFolder } = usePlatform();
  const run = useRun();
  const { acting, act } = useAct();
  const { progress, add, again } = useDiscoveryAdoption({
    onClose: () => {},
    onAdded: () => reread(),
  });
  const [picked, setPicked] = useState<string[]>([]);
  const [ticks, setTicks] = useState<Set<string>>();
  const [past, setPast] = useState(false);
  const { data } = found;
  const used = (data?.projects ?? [])
    .filter((p) => !p.registered && !p.error)
    .sort((a, b) => b.conversations - a.conversations);
  const folders = [
    ...used.map((p) => ({
      path: p.path,
      name: p.name,
      detail: `${counted(p.conversations, 'conversation')}${p.live ? `, ${p.live} running` : ''}`,
    })),
    ...picked.map((path) => ({ path, name: path.split('/').at(-1) ?? path, detail: '' })),
  ];
  // Run again with projects already there ticks nothing, so a quick Continue adds none.
  const ticked =
    ticks ?? new Set(props.registered ? [] : folders.slice(0, TICKED).map((f) => f.path));
  const tick = (path: string, on: boolean) => {
    const next = new Set(ticked);
    if (on) next.add(path);
    else next.delete(path);
    setTicks(next);
  };
  const chosen = folders.filter((f) => ticked.has(f.path));
  const conversations = used.reduce(
    (sum, p) => sum + (ticked.has(p.path) ? p.conversations : 0),
    0,
  );
  const reread = () => {
    // The scan takes a while, and only a part opened again needs it.
    void found.refresh();
    return props.onRegistered();
  };
  /** On to the next part; opened again, this one starts from a new list. */
  const next = () => {
    again();
    setTicks(undefined);
    setPicked([]);
    props.onNext();
  };
  const addTicked = () =>
    void act(async () => {
      const added = new Set<string>();
      const taken = past ? used.filter((p) => ticked.has(p.path)) : [];
      for (const { path } of chosen.filter((f) => !taken.some((p) => p.path === f.path)))
        if (!(await run('projects.register', { path }))) {
          // Those before it are in: they leave the list, and count for Continue.
          setPicked((current) => current.filter((each) => !added.has(each)));
          setTicks(new Set([...ticked].filter((each) => !added.has(each))));
          await reread();
          return undefined;
        } else added.add(path);
      if (data && taken.length > 0) {
        // Stays here, on what it did, until Continue.
        await add(
          taken.map((p) => ({ path: p.path, name: p.name, ids: listedIds(data, p), live: false })),
        );
        return undefined;
      }
      await run('config.set', { path: 'onboarding.discovery', value: 'complete' });
      await reread();
      next();
      return undefined;
    });
  if (progress)
    return (
      <div className="space-y-4">
        <DiscoveryProgressPanel progress={progress} />
        {progress.summary && (
          <div className="flex justify-end">
            {props.registered > 0 ? (
              <Button data-testid="onboarding-continue" onClick={next}>
                Continue
              </Button>
            ) : (
              <Button data-testid="onboarding-again" onClick={again}>
                Pick again
              </Button>
            )}
          </div>
        )}
      </div>
    );
  return (
    <div className="space-y-4">
      {!data && found.busy && (
        <Working>Looking through your Claude Code and Codex conversations for projects.</Working>
      )}
      {(data || !found.busy) && folders.length === 0 && (
        <Muted>
          {found.error
            ? 'Mesa could not look for them. Pick a folder with a Git repository to start with.'
            : 'None found yet. Pick a folder with a Git repository to start with.'}
        </Muted>
      )}
      {folders.length > 0 && (
        <div className="flex items-center justify-between gap-2">
          <Muted>
            {chosen.length} of {folders.length} selected
          </Muted>
          <Button
            variant="ghost"
            size="sm"
            data-testid="onboarding-select-all"
            disabled={acting}
            onClick={() =>
              setTicks(new Set(chosen.length === folders.length ? [] : folders.map((f) => f.path)))
            }
          >
            {chosen.length === folders.length ? 'Select none' : 'Select all'}
          </Button>
        </div>
      )}
      {folders.length > 0 && (
        <div className="max-h-72 space-y-2 overflow-y-auto">
          {folders.map((folder) => (
            <DiscoveredProjectRow
              key={folder.path}
              project={{ name: folder.name, path: folder.path, registered: false }}
              verb="Register"
              detail={
                folder.detail && <p className="text-muted-foreground text-xs">{folder.detail}</p>
              }
              disabled={acting}
              tick={{ checked: ticked.has(folder.path), onChange: (on) => tick(folder.path, on) }}
            />
          ))}
        </div>
      )}
      <Button
        variant="ghost"
        size="sm"
        disabled={acting}
        onClick={() =>
          void act(async () => {
            const folder = await pickFolder();
            if (folder && !folders.some((f) => f.path === folder)) {
              setPicked((current) => [...current, folder]);
              tick(folder, true);
            }
            return undefined;
          })
        }
      >
        <FolderPlus aria-hidden /> Add another folder...
      </Button>
      {used.length > 0 && (
        <Label
          htmlFor="onboarding-past"
          className="flex items-start gap-3 font-normal leading-normal"
        >
          <Checkbox
            id="onboarding-past"
            className="mt-0.5"
            checked={past}
            disabled={acting}
            onCheckedChange={(on) => setPast(on === true)}
          />
          <span>
            Bring in their past conversations too
            <Muted size="xs">
              Each shows in the sidebar, to resume in Mesa. The originals stay where they are.
            </Muted>
          </span>
        </Label>
      )}
      <div className="flex justify-end">
        <Button
          data-testid="onboarding-continue"
          disabled={acting || (chosen.length === 0 && props.registered === 0)}
          onClick={addTicked}
        >
          {chosen.length === 0
            ? 'Continue'
            : `Add ${counted(chosen.length, 'project')}${past && conversations ? ` and ${counted(conversations, 'conversation')}` : ''}`}
        </Button>
      </div>
    </div>
  );
}

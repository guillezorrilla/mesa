import { useState } from 'react';
import { Notice } from '@/components/status/Notice';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';
import { MoveTick } from './MoveTick';
import { idOf, PARTS, partsLine } from './moveText';
import { StaysNotes } from './StaysNotes';
import type { useChoice } from './useChoice';

/** What goes to the machine in one row, and the list to choose from. */
export function BringWork(props: { name: string; choice: ReturnType<typeof useChoice> }) {
  const { all, choice, error, ready, whole, setAll, setPart, setProject } = props.choice;
  const [open, setOpen] = useState(false);
  const { projects, without } = choice;
  const some = projects.length > 0 && projects.length < all.length;
  const count = `${projects.length} of ${all.length} ${all.length === 1 ? 'project' : 'projects'}`;
  return (
    <section aria-label="Bring your work" className="space-y-2">
      <h3 className="font-medium text-sm">Bring your work</h3>
      {error && <Notice title="Your projects could not be read">{error}</Notice>}
      <div className="divide-y overflow-hidden rounded-lg border">
        <div className="flex items-center gap-3 px-4 py-3">
          <div className="min-w-0 flex-1">
            <p className="text-sm">{whole ? 'Everything on this Mac' : 'What you chose'}</p>
            <Muted size="xs">{[count, partsLine(without)].filter(Boolean).join(', ')}</Muted>
          </div>
          <Button size="sm" variant="outline" aria-expanded={open} onClick={() => setOpen(!open)}>
            {open ? 'Done' : 'Choose'}
          </Button>
        </div>
        {open && all.length > 0 && (
          <div className="space-y-3 px-4 py-3">
            <Label className="gap-3">
              <Checkbox
                checked={some ? 'indeterminate' : projects.length > 0}
                onCheckedChange={(on) => setAll(on === true)}
              />
              All projects
            </Label>
            <div className="grid grid-cols-2 gap-x-4 gap-y-3 pl-7">
              {all.map((name) => (
                <Label key={name} className="min-w-0 gap-3 font-normal">
                  <Checkbox
                    checked={projects.includes(name)}
                    onCheckedChange={(on) => setProject(name, on === true)}
                  />
                  <span className="truncate" title={name}>
                    {name}
                  </span>
                </Label>
              ))}
            </div>
          </div>
        )}
        {open && (
          <div>
            {PARTS.map(({ part, title, line }) => (
              <MoveTick
                key={part}
                id={idOf(part)}
                title={title}
                line={line}
                on={!without.includes(part)}
                onChange={(on) => setPart(part, on)}
              />
            ))}
          </div>
        )}
      </div>
      <Muted size="xs">
        These are copies. This Mac keeps everything. Keys and sign-ins never go by themselves.
        {!without.includes('settings') &&
          ' The skills of this Mac go too, as all its profiles share them.'}
      </Muted>
      {/* What was read is of one choice: another choice is read again. */}
      {ready && <StaysNotes key={JSON.stringify(choice)} name={props.name} choice={choice} />}
    </section>
  );
}

import type { ProjectRow } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import type { ReactNode } from 'react';
import { Muted } from '@/components/text/Muted';
import { Label } from '@/components/ui/label';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';
import { PlaceText } from '@/lib/place/PlaceText';
import { ProjectField } from '../../fields/ProjectField';

/** Get the shared project, go on in General, or go on in a project of the person's own. */
export type WithoutProject = 'get' | 'none' | 'other';

/** The shared project is not on this Mac: what that means, and the ways on. None is a project picked
 * for the person, and nothing is cloned here: getting it opens Mesa's own confirmation. */
export function SharedWithoutProject(props: {
  name: string;
  /** Its repository in full; none when the share names none. */
  url?: string;
  files: number;
  projects: ProjectRow[] | undefined;
  choice: WithoutProject;
  picked?: string;
  disabled: boolean;
  onChoose: (choice: WithoutProject) => void;
  onPick: (project: string) => void;
}) {
  const { name, url, files, choice, disabled } = props;
  const what = files ? `the ${counted(files, 'file')}` : 'its files';
  return (
    <section data-testid="shared-no-project" className="grid gap-3">
      <div className="grid gap-1">
        <h3 className="break-words text-sm font-semibold">
          <PlaceText>{name} is not on this Mac</PlaceText>
        </h3>
        <Muted>You can still continue, but the agent cannot open, run or change {what}.</Muted>
      </div>
      <RadioGroup
        aria-label="How to continue"
        value={choice}
        disabled={disabled}
        onValueChange={(next) => props.onChoose(next as WithoutProject)}
        className="gap-0 divide-y rounded-lg border bg-card"
      >
        {url && (
          <Way
            value="get"
            title="Get the project"
            detail="Copies it to this Mac after you confirm, then comes back here."
          >
            <code data-testid="shared-repository" className="break-all font-mono text-xs">
              {url}
            </code>
          </Way>
        )}
        <Way
          value="none"
          title="Continue without the code"
          detail="Opens in General. The agent is told the files are missing."
        />
        <Way
          value="other"
          title="Use another project of mine"
          detail="You choose which one. The changes are not added to it."
        />
      </RadioGroup>
      {choice === 'other' && (
        <ProjectField
          id="shared-project"
          aria-label="Project to continue in"
          placeholder="Choose a project"
          projects={props.projects}
          value={props.picked ?? ''}
          disabled={disabled}
          onChange={(event) => props.onPick(event.target.value)}
        />
      )}
    </section>
  );
}

function Way(props: {
  value: WithoutProject;
  title: string;
  detail: string;
  children?: ReactNode;
}) {
  const id = `shared-way-${props.value}`;
  return (
    <Label htmlFor={id} className="items-start gap-2.5 px-3 py-2.5 font-normal">
      <RadioGroupItem id={id} data-testid={id} value={props.value} className="mt-0.5" />
      <span className="grid min-w-0 gap-1">
        <span className="leading-snug">{props.title}</span>
        <span className="text-xs leading-snug text-muted-foreground">
          <PlaceText>{props.detail}</PlaceText>
        </span>
        {props.children}
      </span>
    </Label>
  );
}

import type { Config, DoctorReport, ProjectRow } from '@mesa/core';
import { useState } from 'react';
import { PageHeader } from '@/components/layout/PageHeader';
import { StepSection } from '@/components/steps/StepSection';
import { useAct } from '@/lib/calls/useAct';
import { type CommandState, useRun } from '@/lib/calls/useCommand';
import { FirstSessionStep } from './FirstSessionStep';
import { ProjectsStep } from './ProjectsStep';
import { RequirementsStep } from './RequirementsStep';
import { VaultStep } from './VaultStep';

/**
 * The first run, one part open at a time: a vault (which creates the profile), what sessions need,
 * the projects with their conversations, then a first session. After the vault, the part is
 * `onboarding.step` plus one, so leaving and coming back resumes where it was; a done one opens again.
 */
export function OnboardingScreen(props: {
  doctor: CommandState<DoctorReport>;
  config: Config | undefined;
  projects: readonly ProjectRow[];
  onInitialised: () => Promise<void>;
  onConfigChanged: () => Promise<void>;
  onProjectsChanged: () => Promise<void>;
  /** Onboarding is complete: the session it started, or none for the board. */
  onDone: (session?: string) => void;
}) {
  const run = useRun();
  const { act } = useAct();
  /** A done part opened again. */
  const [again, setAgain] = useState<number>();
  const obsidian = props.doctor.data?.checks.find((c) => c.name === 'obsidian')?.ok ?? true;
  // In order; after the vault, the saved `onboarding.step` indexes the rest.
  const steps = [
    {
      title: 'Where notes live',
      line: 'Mesa keeps notes, decisions and receipts as plain Markdown in an Obsidian vault on this Mac.',
      body: () => (
        <VaultStep
          obsidian={obsidian}
          onObsidianInstalled={props.doctor.refresh}
          onCreated={props.onInitialised}
        />
      ),
    },
    {
      title: 'What sessions need',
      line: 'Sessions run in tmux with Claude Code, Codex or Antigravity. You need tmux and one agent.',
      body: () => <RequirementsStep doctor={props.doctor} onNext={next} />,
    },
    {
      title: 'Your projects and conversations',
      line: 'Mesa starts with the folders where you already use Claude Code or Codex.',
      body: () => (
        <ProjectsStep
          registered={props.projects.length}
          onRegistered={props.onProjectsChanged}
          onNext={next}
        />
      ),
    },
    {
      title: 'First session',
      line: 'Start a coding agent in one of your projects. It opens in a live terminal.',
      body: () => (
        <FirstSessionStep
          projects={props.projects}
          doctor={props.doctor.data}
          onDone={props.onDone}
        />
      ),
    },
  ];
  const step = props.config ? Math.min(props.config.onboarding.step + 1, steps.length - 1) : 0;
  const shown = again ?? step;
  const next = () => {
    if (again !== undefined) return setAgain(undefined);
    void act(async () => {
      if (!(await run('config.set', { path: 'onboarding.step', value: step }))) return undefined;
      await props.onConfigChanged();
      return undefined;
    });
  };
  return (
    <section data-testid="onboarding" className="mx-auto max-w-2xl space-y-4">
      <PageHeader
        title="Set up Mesa"
        description="Four short parts, and your first session is running."
      />
      <ol className="space-y-2">
        {steps.map(({ title, line, body }, index) => (
          <StepSection
            key={title}
            n={index + 1}
            title={title}
            line={line}
            done={index < step}
            open={index === shown}
            // The vault is made once, and the part to do now folds only when a done one opens.
            onToggle={
              index > 0 && index <= step && !(index === step && index === shown)
                ? () => setAgain(index === step || index === shown ? undefined : index)
                : undefined
            }
          >
            {(index > 0 || step === 0) && body()}
          </StepSection>
        ))}
      </ol>
    </section>
  );
}

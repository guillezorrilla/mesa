import type { ImpactReport, Marked } from '@mesa/core';
import { commandWith, type Recorded } from '../spec';

export type Lesson = {
  source: string;
  project: string;
  lesson: string;
  when: string;
  path?: string;
  tool?: string;
  supersedes?: string;
};

/** Impact: what Mesa decided and kept, for the profile, one project or one session. */
export const impactCommands = {
  'impact.mark': commandWith<{ moment: string; undo?: boolean; reason?: Marked['mark'] }, Marked>(
    ({ moment, undo, reason }) => [
      'impact',
      'mark',
      moment,
      ...(undo ? ['--undo'] : []),
      ...(reason ? ['--reason', reason] : []),
    ],
  ),
  'impact.lesson': commandWith<
    Lesson & { approve?: boolean },
    { preview: Lesson } | Recorded<Marked>
  >((draft) => [
    'impact',
    'mark',
    draft.source,
    `--lesson=${draft.lesson}`,
    `--when=${draft.when}`,
    ...(draft.path ? [`--path=${draft.path}`] : []),
    ...(draft.tool ? [`--tool=${draft.tool}`] : []),
    ...(draft.supersedes ? [`--supersedes=${draft.supersedes}`] : []),
    ...(draft.approve ? ['--approve'] : []),
  ]),
  'impact.report': commandWith<{ days?: number; project?: string; session?: string }, ImpactReport>(
    ({ days, project, session }) => [
      'impact',
      ...(days ? ['--days', String(days)] : []),
      ...(project ? ['--project', project] : []),
      ...(session ? ['--session', session] : []),
    ],
  ),
};

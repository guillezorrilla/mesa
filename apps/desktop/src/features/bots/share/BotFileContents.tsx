import type { BotFile } from '@mesa/core';
import { AGENT_LABELS, counted } from '@mesa/core/browser';
import type { ReactNode } from 'react';

/** What a bot's file holds, as a list: all of it that another person would read. `wakes` says when each rule and check-in would run. */
export function BotFileContents(props: {
  file: BotFile;
  wakes?: readonly { name: string; when: string }[];
}) {
  const { file } = props;
  const when = (name: string) => {
    const at = props.wakes?.find((each) => each.name === name)?.when;
    return at ? `${name} (${at})` : name;
  };
  const texts = (items: readonly string[] = []) =>
    items.length > 0 && (
      <ul className="list-disc space-y-0.5 pl-4">
        {items.map((text, at) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: a fixed list, whose texts may repeat
          <li key={at} className="break-words">
            {text}
          </li>
        ))}
      </ul>
    );
  const agent = AGENT_LABELS[file.agent as keyof typeof AGENT_LABELS] ?? file.agent;
  const lines: [string, ReactNode][] = [
    ['Name', file.name],
    ['Purpose', file.purpose],
    [
      'Goals',
      texts(
        file.goals?.map((g) => `${g.text} (${counted(g.milestones?.length ?? 0, 'milestone')})`),
      ),
    ],
    ['Rules', texts(file.rules?.map((rule) => `${when(rule.name)}: ${rule.prompt}`))],
    [
      'Check-ins',
      Object.keys(file.checkIns ?? {})
        .map(when)
        .join(', '),
    ],
    ['Runs with', [agent, file.model, file.effort].filter(Boolean).join(', ')],
    ['Skills', file.skills?.join(', ')],
    ['Lessons', texts(file.lessons)],
  ];
  return (
    <section aria-label="What is in the file" className="rounded-md border p-3 text-sm">
      <dl className="grid grid-cols-[6rem_minmax(0,1fr)] gap-x-3 gap-y-1.5">
        {lines.map(([name, value]) => (
          <div key={name} className="contents">
            <dt className="text-muted-foreground">{name}</dt>
            <dd className="whitespace-pre-wrap break-words">
              {value || <span className="text-muted-foreground">None</span>}
            </dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

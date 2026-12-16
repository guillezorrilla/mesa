import { useCrewChat } from './CrewChat';
import { CrewChatCard } from './CrewChatCard';
import { GoneWorkerRow, WorkerStartRow } from './WorkerStartRow';

/**
 * A `mesa worker` call in a coordinator's chat (#1350, design C): one card per call, a row per
 * worker it started, each live from the crew (WorkerStartRow). A worker the crew no longer holds
 * (removed, or not this session's) shows its id only.
 */
export function WorkerStartCard(props: { workers: readonly string[]; command: string }) {
  const crew = useCrewChat();
  const count = props.workers.length;
  // A longer script's first line says nothing of the start: only a plain `mesa worker` call shows.
  const command = /^\S+ (mesa worker (?!--help).*)/.exec(props.command)?.[1];
  return (
    <CrewChatCard
      label="Workers started"
      testId="worker-start-card"
      title={
        <span className="shrink-0 font-medium text-sm">
          Started {count} {count === 1 ? 'worker' : 'workers'}
        </span>
      }
      aside={
        command && (
          <code
            className="ml-auto truncate font-mono text-muted-foreground text-xs"
            title={command}
          >
            {command}
          </code>
        )
      }
    >
      <ul className="grid gap-0.5 p-1.5">
        {props.workers.map((id) => {
          const card = crew?.cards.find((each) => each.worker?.id === id);
          return card && crew ? (
            <WorkerStartRow key={id} card={card} actions={crew.actions} />
          ) : (
            <GoneWorkerRow key={id} id={id} known={Boolean(crew?.crew.data)} />
          );
        })}
      </ul>
    </CrewChatCard>
  );
}

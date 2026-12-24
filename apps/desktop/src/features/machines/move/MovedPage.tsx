import type { MachineMoveUse } from '@mesa/core';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { GoRow, GoRows } from '../dialog/GoRows';
import { MachinePage } from '../dialog/MachinePage';
import { MoveGroup } from './MoveGroup';
import { MoveRow } from './MoveRow';

/** Everything arrived: which of the two is used from now on. */
export function MovedPage(props: {
  name: string;
  acting: boolean;
  error: string | undefined;
  /** It is the one in use, but not all could be turned on there. */
  used: MachineMoveUse | undefined;
  onUse: () => void;
  onLater: () => void;
  onMore: () => void;
  /** Goes on after `used`. */
  onNext: () => void;
}) {
  const { name, acting, used } = props;
  return (
    <MachinePage
      title={`${name} has your work`}
      line="Every copy was compared, and matches."
      foot={
        <div className="flex justify-end">
          {used ? (
            <Button onClick={props.onNext}>Go on</Button>
          ) : (
            <Button variant="outline" disabled={acting} onClick={props.onMore}>
              Copy more
            </Button>
          )}
        </div>
      }
    >
      {used ? (
        <MoveGroup title={`Not on yet on ${name}`}>
          {used.failed.map((each) => (
            <MoveRow key={each.name} title={each.name} line={each.why} />
          ))}
        </MoveGroup>
      ) : (
        <>
          <GoRows title="Where do you want to work from now on?">
            <GoRow
              title={`Use ${name}`}
              line="Bots and automations start there and pause on this Mac, so nothing runs twice."
              disabled={acting}
              onGo={props.onUse}
            />
            <GoRow
              title="Not yet, I want to look first"
              line={`This Mac goes on as before. They stay paused on ${name}.`}
              disabled={acting}
              onGo={props.onLater}
            />
          </GoRows>
          {acting && <Working>Pausing here first, then starting there.</Working>}
          <ErrorLine>{props.error}</ErrorLine>
        </>
      )}
      <Muted size="xs">You can undo the copy in Settings, Machines.</Muted>
    </MachinePage>
  );
}

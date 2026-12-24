import type { GoogleDeleted } from '@mesa/core';
import { useEffect, useEffectEvent, useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import type { Place } from '@/lib/place/usePlace';
import { askMac } from '../askMac';
import { OutLink } from '../OutLink';

/** Says what is lost with a machine at Google, deletes it after the second yes, and says whether it is gone. */
export function DeleteAsk(props: {
  name: string;
  place: Place;
  onKeep: () => void;
  onGone: (message: string) => void;
}) {
  const { name, place } = props;
  const { acting, act } = useAct();
  const [said, setSaid] = useState<GoogleDeleted>();
  const [error, setError] = useState<string>();
  const ask = (yes: boolean) =>
    void act(async () => {
      setError(undefined);
      const answer = await askMac(place.mac, 'machines.delete', { name, yes });
      if (!answer.ok) setError(answer.error.message);
      else if (answer.data.state === 'gone') {
        if (place.machine === name) place.show();
        props.onGone(answer.data.message);
        await place.refreshKnown();
      } else setSaid(answer.data);
      return undefined;
    });
  const first = useEffectEvent(() => ask(false));
  useEffect(() => first(), []);
  const unsure = said?.state === 'unsure';
  return (
    <div className="space-y-2 text-sm">
      {!said && !error && <Working>Looking at what is on it.</Working>}
      {said && !unsure && <p className="wrap-anywhere">{said.message}</p>}
      <ErrorLine className="wrap-anywhere">
        {error ?? (unsure ? said.message : undefined)}
      </ErrorLine>
      <div className="flex flex-wrap gap-2">
        {(said || error) && (
          <Button
            size="sm"
            variant="destructive"
            disabled={acting}
            // Without what is lost there is nothing to say yes to yet.
            onClick={() => ask(said !== undefined)}
          >
            {acting
              ? 'Deleting'
              : unsure
                ? 'Look again'
                : said
                  ? 'Delete the machine'
                  : 'Try again'}
          </Button>
        )}
        {said?.link && <OutLink link={said.link} />}
        <Button
          size="sm"
          variant="outline"
          disabled={acting && Boolean(said)}
          onClick={props.onKeep}
        >
          {unsure ? 'Close' : 'Keep it'}
        </Button>
      </div>
    </div>
  );
}

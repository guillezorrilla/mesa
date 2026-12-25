import type { CloudDeleted } from '@mesa/core';
import { useEffect, useEffectEvent, useState } from 'react';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Working } from '@/components/status/Working';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import type { Place } from '@/lib/place/usePlace';
import { useEvery } from '@/lib/time/useEvery';
import { askMac } from '../askMac';
import { OutLink } from '../OutLink';
import type { Cloud } from './clouds';
import { NOW_MS } from './useCloud';

/** Says what is lost with a machine Mesa made, deletes it after the second yes, and says whether it is gone. */
export function DeleteAsk(props: {
  name: string;
  cloud: Cloud;
  place: Place;
  onKeep: () => void;
  onGone: (message: string) => void;
}) {
  const { name, cloud, place } = props;
  const { acting, act } = useAct();
  const [said, setSaid] = useState<CloudDeleted>();
  const [error, setError] = useState<string>();
  /** A sign-in ends by itself, at Amazon within hours: then it goes before the delete. */
  const signedOut = said?.why === 'signed-out';
  const ask = (yes: boolean) =>
    void act(async () => {
      setError(undefined);
      if (signedOut) {
        const signed = await askMac(place.mac, 'machines.create', {
          cloud: cloud.id,
          signIn: true,
        });
        const wrong = signed.ok ? signed.data.at === 'sign-in' && signed.data : signed.error;
        if (wrong) {
          setError(wrong.message);
          return undefined;
        }
      }
      const answer = await askMac(place.mac, 'machines.delete', { name, yes });
      if (!answer.ok) setError(answer.error.message);
      else if (answer.data.state === 'gone') {
        if (place.machine === name) place.show();
        props.onGone(answer.data.message);
        await place.refreshKnown();
      } else setSaid(answer.data);
      return undefined;
    });
  const deleting = acting && said !== undefined;
  useEvery(place.refreshKnown, deleting ? NOW_MS : undefined);
  const now = place.known?.machines.find((each) => each.name === name)?.cloud?.now;
  const first = useEffectEvent(() => ask(false));
  useEffect(() => first(), []);
  const unsure = said?.state === 'unsure';
  const again = signedOut ? `Sign in to ${cloud.short} and delete` : 'Look again';
  return (
    <div className="space-y-2 text-sm">
      {!said && !error && <Working>Looking at what is on it.</Working>}
      {said && !unsure && <p className="wrap-anywhere">{said.message}</p>}
      {deleting && !signedOut && (
        <Working>
          {now ?? 'Shutting the machine down and deleting it'}. This can take some minutes.
        </Working>
      )}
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
              ? signedOut
                ? 'Finish in your browser'
                : 'Deleting'
              : unsure
                ? again
                : said
                  ? 'Delete the machine'
                  : 'Try again'}
          </Button>
        )}
        {said?.link && <OutLink link={said.link} />}
        <Button size="sm" variant="outline" disabled={deleting} onClick={props.onKeep}>
          {unsure ? 'Close' : 'Keep it'}
        </Button>
      </div>
    </div>
  );
}

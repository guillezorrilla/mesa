import { useSyncExternalStore } from 'react';
import { View } from 'react-native';
import { ErrorNote } from '@/components/ErrorNote';
import { UpdatedLine } from '../mac/kept/UpdatedLine';
import type { MacLink } from '../mac/macLink';
import type { Listing } from './agentRows';
import { offlineText } from './offlineText';

/** A lost heartbeat shows immediately, even before the first list call settles. */
export function OfflineNote({
  link,
  listing,
  name,
  now,
}: {
  link: MacLink;
  listing?: Listing;
  name?: string;
  now?: number;
}) {
  const lost = useSyncExternalStore(link.onAvailability, () =>
    link.unavailable(listing?.offline ? listing.at : undefined),
  );
  if (!lost)
    return listing ? <UpdatedLine at={listing.keptAt} name={name} className="px-4" /> : null;
  const text =
    !listing?.offline || now === undefined
      ? `${name ?? 'Your Mac'} is not answering. It may be asleep or offline.`
      : offlineText(listing?.offline?.heardAt, now, name);
  return (
    <View className="px-4">
      <ErrorNote text={text} />
    </View>
  );
}

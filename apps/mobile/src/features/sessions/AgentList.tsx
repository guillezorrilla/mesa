import type { PhoneGate, PhoneRow } from '@mesa/core/phone';
import { router } from 'expo-router';
import Bot from 'lucide-react-native/icons/bot';
import { type ReactNode, use, useState } from 'react';
import { RefreshControl, SectionList, View } from 'react-native';
import { CardSlice } from '@/components/CardSlice';
import { EmptyState } from '@/components/EmptyState';
import { GroupHeader } from '@/components/GroupHeader';
import { GateRow } from '../gates/GateRow';
import { UpdatedLine } from '../mac/kept/UpdatedLine';
import type { Mac } from '../mac/macsContext';
import { AgentFilters } from './AgentFilters';
import {
  type Listing,
  type MacUpdate,
  mergeListings,
  type OnMac,
  offeredFilter,
  placeOf,
  type RowFilter,
} from './agentRows';
import { agentsEmpty } from './agentsEmpty';
import { AgentBlock } from './blocks/AgentBlock';
import {
  type Block,
  blockKey,
  blocksOf,
  filterBlocks,
  groupBlocks,
  isGate,
} from './blocks/agentBlocks';
import { OfflineNote } from './OfflineNote';

/**
 * Every paired Mac's sessions under `header`, live, a coordinator and its workers as one block,
 * grouped Needs you (with open decision gates), Working, Done, and filtered by project, Mac or
 * unread; a crew is folded until opened, or until a filter finds one of its workers.
 */
export function AgentList({
  header,
  macs,
  listing,
  updates,
  gates,
  filter,
  onFilter,
  refreshing,
  onRefresh,
  onMark,
  onArchive,
}: {
  header: ReactNode;
  macs: Pick<Mac, 'id' | 'name'>[];
  listing: Promise<Listing[]>;
  updates: MacUpdate[];
  gates: OnMac<PhoneGate>[];
  filter: RowFilter;
  onFilter: (filter: RowFilter) => void;
  refreshing: boolean;
  onRefresh: () => void;
  onMark: (row: OnMac<PhoneRow>, unread: boolean) => void;
  onArchive: (row: OnMac<PhoneRow>) => void;
}) {
  const listed = use(listing);
  const rows = mergeListings(listed, updates);
  const several = macs.length > 1;
  const shown = offeredFilter(
    filter,
    rows.flatMap((row) => row.project ?? []),
    macs,
  );
  const nameOf = (mac: string) => macs.find((m) => m.id === mac)?.name;
  const shownGates = gates.filter((gate) => !shown.mac || gate.mac === shown.mac);
  const now = Date.now();
  // The crews the person opened or folded; the rest are folded.
  const [picked, setPicked] = useState<ReadonlyMap<string, boolean>>(new Map());
  // A crew a filter opened is folded on its own, so one folded before still opens for a search.
  const pickKey = (block: Block) => `${blockKey(block)}${block.found ? ' found' : ''}`;
  const isOpen = (block: Block) => picked.get(pickKey(block)) ?? block.found ?? false;
  return (
    <SectionList
      contentInsetAdjustmentBehavior="automatic"
      className="flex-1 bg-background"
      contentContainerClassName="pb-4"
      sections={groupBlocks(filterBlocks(blocksOf(rows), shown), shownGates)}
      keyExtractor={(item) => (isGate(item) ? `${item.mac}:${item.id}` : blockKey(item))}
      refreshControl={<RefreshControl refreshing={refreshing} onRefresh={onRefresh} />}
      // A tap while searching presses what it lands on, instead of only closing the keyboard.
      keyboardShouldPersistTaps="handled"
      keyboardDismissMode="on-drag"
      ListHeaderComponent={
        <View className="gap-2 pb-2">
          {header}
          {listed.map((one) =>
            one.offline ? (
              <View key={one.mac} className="px-4">
                <OfflineNote
                  heardAt={one.offline.heardAt}
                  now={now}
                  name={several ? nameOf(one.mac) : undefined}
                />
              </View>
            ) : (
              <UpdatedLine
                key={one.mac}
                at={one.keptAt}
                name={several ? nameOf(one.mac) : undefined}
                className="px-4"
              />
            ),
          )}
          <AgentFilters macs={macs} rows={rows} filter={shown} onChange={onFilter} />
        </View>
      }
      ListEmptyComponent={
        <EmptyState icon={Bot} {...agentsEmpty(rows.length, filter.query, several)} />
      }
      renderSectionHeader={({ section }) => (
        <GroupHeader title={section.title} count={section.count} />
      )}
      renderItem={({ item, index, section }) => (
        <CardSlice first={index === 0} last={index === section.data.length - 1} className="mx-3">
          {isGate(item) ? (
            <GateRow gate={item} />
          ) : (
            <AgentBlock
              block={item}
              group={section.key}
              place={placeOf(item.row.project, several ? nameOf(item.row.mac) : undefined)}
              now={now}
              open={isOpen(item)}
              onToggle={() => setPicked(new Map(picked).set(pickKey(item), !isOpen(item)))}
              onOpen={({ id, mac }) =>
                router.push({ pathname: '/agents/[id]', params: { id, mac } })
              }
              onMark={onMark}
              onArchive={onArchive}
            />
          )}
        </CardSlice>
      )}
    />
  );
}

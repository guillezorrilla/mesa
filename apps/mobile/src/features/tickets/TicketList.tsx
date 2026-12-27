import { type CallResult, groupByStatus } from '@mesa/core/phone';
import { router } from 'expo-router';
import { type ReactNode, use } from 'react';
import { RefreshControl, SectionList, View } from 'react-native';
import { BusyLine } from '@/components/BusyLine';
import { CardSlice } from '@/components/CardSlice';
import { ErrorNote } from '@/components/ErrorNote';
import { GroupHeader } from '@/components/GroupHeader';
import { Text } from '@/components/ui/text';
import { keptChoice } from '@/lib/keptChoice';
import { useGroupFolds } from '@/lib/useGroupFolds';
import { useKept } from '@/lib/useKept';
import type { MacRead } from '../mac/tryCall';
import { type Selection, WorkFilters } from '../work/WorkFilters';
import { StatusIcon } from './StatusIcon';
import { TicketRow } from './TicketRow';
import { noTicketsText } from './ticketText';
import { inView, viewChoices } from './ticketViews';

const capitalized = (status: string) => status.charAt(0).toUpperCase() + status.slice(1);

/** View counts stay stable as the search narrows the status groups. */
export function TicketList({
  project,
  query,
  tickets,
  header,
  refreshing,
  onRefresh,
}: {
  project: Selection;
  query: string;
  tickets: Promise<MacRead<CallResult<'tickets'>>> | null;
  header: ReactNode;
  refreshing: boolean;
  onRefresh: () => void;
}) {
  const { result, error } = tickets ? use(tickets) : {};
  const [view, setView] = useKept(`tickets.view.${project.value}`);
  const views = result?.views ?? [];
  const all = result?.tickets ?? [];
  const choices = viewChoices(views, all);
  const current = keptChoice(choices, view);
  // A view that lists nothing may say why (a board with no active sprint).
  const empty =
    query && all.length
      ? 'No matching tickets.'
      : (views.find((v) => v.name === current)?.note ?? noTicketsText(views.length));
  const problems = [
    ...(error ? [error] : []),
    ...views.flatMap((v) => (v.error ? [`${v.name}: ${v.error}`] : [])),
  ];
  const fold = useGroupFolds({ query, view: current });
  const groups = groupByStatus(inView(all, current, query)).map((group) => {
    const { open, onToggle } = fold(
      group.id,
      query ? 'found' : 'normal',
      !!query || group.category !== 'done',
    );
    return { ...group, key: group.id, open, onToggle, data: open ? group.rows : [] };
  });
  return (
    <SectionList
      contentInsetAdjustmentBehavior="automatic"
      className="flex-1 bg-background"
      contentContainerClassName="pb-4"
      keyboardShouldPersistTaps="handled"
      keyboardDismissMode="on-drag"
      sections={groups}
      keyExtractor={(t) => t.id}
      refreshControl={<RefreshControl refreshing={refreshing} onRefresh={onRefresh} />}
      ListHeaderComponent={
        <>
          {header}
          <WorkFilters
            project={project}
            filter={{ label: 'View', choices, value: current, onChange: setView }}
          />
          {problems.length ? (
            <View className="gap-2 px-4 pb-2">
              {problems.map((p) => (
                <ErrorNote key={p} text={p} />
              ))}
            </View>
          ) : null}
        </>
      }
      ListEmptyComponent={
        !tickets ? (
          <View className="p-4">
            <BusyLine label="Reading its tickets..." />
          </View>
        ) : error ? undefined : (
          <Text className="px-4 py-8 text-center text-muted-foreground">{empty}</Text>
        )
      }
      renderSectionHeader={({ section }) => (
        <GroupHeader
          mark={<StatusIcon category={section.category} />}
          title={capitalized(section.status)}
          count={section.rows.length}
          open={section.open}
          onToggle={section.onToggle}
        />
      )}
      renderItem={({ item, index, section }) => (
        <CardSlice first={index === 0} last={index === section.data.length - 1} className="mx-3">
          <TicketRow
            ticket={item}
            onPress={() =>
              router.push({
                pathname: '/work/ticket',
                params: {
                  id: item.id,
                  project: project.value,
                  ...(item.site ? { site: item.site } : {}),
                },
              })
            }
          />
        </CardSlice>
      )}
    />
  );
}

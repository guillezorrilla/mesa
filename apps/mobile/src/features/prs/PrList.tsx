import type { CallResult } from '@mesa/core/phone';
import { router } from 'expo-router';
import { type ReactNode, use } from 'react';
import { RefreshControl, SectionList, View } from 'react-native';
import { CardSlice } from '@/components/CardSlice';
import { CountChips } from '@/components/CountChips';
import { ErrorNote } from '@/components/ErrorNote';
import { GroupHeader } from '@/components/GroupHeader';
import { StateDot } from '@/components/StateDot';
import { Text } from '@/components/ui/text';
import { ALL, keptChoice } from '@/lib/keptChoice';
import { useKept } from '@/lib/useKept';
import { UpdatedLine } from '../mac/kept/UpdatedLine';
import type { MacRead } from '../mac/tryCall';
import { PrRow } from './PrRow';
import { bucketChoices, groupPrs } from './prGroups';
import { bucketColor } from './prText';

/**
 * The queue grouped by bucket, most urgent first, under `header` and the buckets as counted chips
 * (the picked one kept across visits), each PR opening its screen.
 */
export function PrList({
  answer,
  header,
  refreshing,
  onRefresh,
}: {
  answer: Promise<MacRead<CallResult<'prs'>>>;
  header?: ReactNode;
  refreshing: boolean;
  onRefresh: () => void;
}) {
  const { result, error, keptAt } = use(answer);
  const now = Date.now();
  const [kept, setBucket] = useKept('prs.bucket');
  const sections = groupPrs(result?.prs ?? []);
  const choices = bucketChoices(sections);
  const bucket = keptChoice(choices, kept);
  return (
    <SectionList
      contentInsetAdjustmentBehavior="automatic"
      className="flex-1 bg-background"
      contentContainerClassName="pb-4"
      sections={bucket === ALL ? sections : sections.filter((s) => s.key === bucket)}
      keyExtractor={(pr) => `${pr.project}#${pr.number}`}
      refreshControl={<RefreshControl refreshing={refreshing} onRefresh={onRefresh} />}
      ListHeaderComponent={
        <>
          {header}
          {choices.length ? (
            <CountChips label="Status" choices={choices} value={bucket} onChange={setBucket} />
          ) : null}
          {error || keptAt || result?.problems.length ? (
            <View className="gap-2 px-4 pb-2">
              {error ? <ErrorNote text={error} /> : <UpdatedLine at={keptAt} />}
              {result?.problems.map((problem) => (
                <Text key={problem} variant="muted">
                  {problem}
                </Text>
              ))}
            </View>
          ) : null}
        </>
      }
      ListEmptyComponent={
        result ? (
          <Text className="px-4 py-8 text-center text-muted-foreground">
            No pull request needs you.
          </Text>
        ) : undefined
      }
      renderSectionHeader={({ section }) => (
        <GroupHeader
          mark={<StateDot color={bucketColor(section.key)} />}
          title={section.title}
          count={section.data.length}
        />
      )}
      renderItem={({ item, index, section }) => (
        <CardSlice first={index === 0} last={index === section.data.length - 1} className="mx-3">
          <PrRow
            pr={item}
            now={now}
            onPress={() =>
              router.push({
                pathname: '/work/pr',
                params: { project: item.project, number: String(item.number) },
              })
            }
          />
        </CardSlice>
      )}
    />
  );
}

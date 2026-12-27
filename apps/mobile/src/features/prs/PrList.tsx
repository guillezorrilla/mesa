import type { CallResult } from '@mesa/core/phone';
import { router } from 'expo-router';
import { type ReactNode, use } from 'react';
import { RefreshControl, SectionList, View } from 'react-native';
import { CardSlice } from '@/components/CardSlice';
import { ErrorNote } from '@/components/ErrorNote';
import { GroupHeader } from '@/components/GroupHeader';
import { StateDot } from '@/components/StateDot';
import { Text } from '@/components/ui/text';
import { useKept } from '@/lib/useKept';
import { useNow } from '@/lib/useNow';
import { UpdatedLine } from '../mac/kept/UpdatedLine';
import type { MacRead } from '../mac/tryCall';
import { WorkFilters } from '../work/WorkFilters';
import { PrRow } from './PrRow';
import { prQueue } from './prGroups';
import { bucketColor } from './prText';

/** The review queue, most urgent first, with the last project and status kept across visits. */
export function PrList({
  answer,
  header,
  query = '',
  refreshing,
  onRefresh,
}: {
  answer: Promise<MacRead<CallResult<'prs'>>>;
  header?: ReactNode;
  query?: string;
  refreshing: boolean;
  onRefresh: () => void;
}) {
  const { result, error, keptAt } = use(answer);
  const now = useNow();
  const [keptProject, setProject] = useKept('prs.project');
  const [keptBucket, setBucket] = useKept('prs.bucket');
  const { projects, project, buckets, bucket, sections } = prQueue(
    result?.prs ?? [],
    keptProject,
    keptBucket,
    query,
  );
  return (
    <SectionList
      contentInsetAdjustmentBehavior="automatic"
      className="flex-1 bg-background"
      contentContainerClassName="pb-4"
      keyboardShouldPersistTaps="handled"
      keyboardDismissMode="on-drag"
      sections={sections}
      keyExtractor={(pr) => `${pr.project}#${pr.number}`}
      refreshControl={<RefreshControl refreshing={refreshing} onRefresh={onRefresh} />}
      ListHeaderComponent={
        <>
          {header}
          {projects.length > 1 ? (
            <WorkFilters
              project={{ choices: projects, value: project, onChange: setProject }}
              filter={{ label: 'Status', choices: buckets, value: bucket, onChange: setBucket }}
            />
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
            {result.prs.length
              ? 'No pull requests match your search.'
              : 'No pull request needs you.'}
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

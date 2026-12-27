import { type PhonePr, projectLabel, shortAgo } from '@mesa/core/phone';
import { ListRow } from '@/components/ListRow';
import { Text } from '@/components/ui/text';
import { WorkMetadata } from '../work/WorkMetadata';
import { prMeta } from './prText';

/** The group already identifies the status. Keep the PR number visible even with long names. */
export function PrRow({ pr, now, onPress }: { pr: PhonePr; now: number; onPress: () => void }) {
  const age = shortAgo(pr.updatedAt, now);
  return (
    <ListRow
      title={pr.title}
      accessibilityLabel={`${pr.title}, ${prMeta(pr)}, ${age}`}
      onPress={onPress}
    >
      <WorkMetadata
        reference={`#${pr.number}`}
        project={projectLabel(pr.project)}
        person={pr.author}
      >
        <Text className="ml-auto text-xs text-muted-foreground">{age}</Text>
      </WorkMetadata>
    </ListRow>
  );
}

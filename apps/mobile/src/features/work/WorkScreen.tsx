import Search from 'lucide-react-native/icons/search';
import X from 'lucide-react-native/icons/x';
import { useState } from 'react';
import { View } from 'react-native';
import { HeaderButton } from '@/components/HeaderButton';
import { SearchInput } from '@/components/SearchInput';
import { SegmentedControl } from '@/components/SegmentedControl';
import { TabHeader } from '@/components/TabHeader';
import { useKept } from '@/lib/useKept';
import { AutomationsScreen } from '../automations/AutomationsScreen';
import { PrsScreen } from '../prs/PrsScreen';
import { TicketsScreen } from '../tickets/TicketsScreen';

const SEGMENTS = [
  { value: 'prs', label: 'PRs' },
  { value: 'tickets', label: 'Tickets' },
  { value: 'automations', label: 'Automations' },
] as const;

const SEARCH = {
  prs: 'Search pull requests',
  tickets: 'Search by key, title or owner',
  automations: 'Search automations',
};

/** Remember the last segment. Search applies only to the list it was opened on. */
export function WorkScreen() {
  const [kept, setSegment] = useKept('work.segment');
  const segment = kept === 'tickets' || kept === 'automations' ? kept : 'prs';
  const [search, setSearch] = useState<string | null>(null);
  const close = () => setSearch(null);
  const header = (
    <TabHeader
      title="Work"
      below={
        <>
          <SegmentedControl
            options={SEGMENTS}
            value={segment}
            onChange={(next) => {
              if (segment !== next) close();
              setSegment(next);
            }}
          />
          {search !== null ? (
            <View className="mt-3">
              <SearchInput autoFocus label={SEARCH[segment]} value={search} onChange={setSearch} />
            </View>
          ) : null}
        </>
      }
    >
      <HeaderButton
        icon={search === null ? Search : X}
        label={search === null ? SEARCH[segment] : 'Close search'}
        onPress={() => (search === null ? setSearch('') : close())}
      />
    </TabHeader>
  );
  const query = search?.trim() ?? '';
  if (segment === 'automations') return <AutomationsScreen header={header} query={query} />;
  return segment === 'prs' ? (
    <PrsScreen header={header} query={query} />
  ) : (
    <TicketsScreen header={header} query={query} onProjectChange={close} />
  );
}

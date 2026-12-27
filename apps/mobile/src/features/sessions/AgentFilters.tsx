import type { PhoneRow } from '@mesa/core/phone';
import Folder from 'lucide-react-native/icons/folder';
import Monitor from 'lucide-react-native/icons/monitor';
import { View } from 'react-native';
import { Chip } from '@/components/Chip';
import { SheetPicker } from '@/components/SheetPicker';
import type { Mac } from '../mac/macsContext';
import { type OnMac, projectChoices, type RowFilter } from './agentRows';

/** What the list shows of `rows`: a project, a Mac when several are paired, and Unread only. */
export function AgentFilters({
  macs,
  rows,
  filter,
  onChange,
}: {
  macs: Pick<Mac, 'id' | 'name'>[];
  rows: OnMac<PhoneRow>[];
  filter: RowFilter;
  onChange: (filter: RowFilter) => void;
}) {
  // Each picker counts what the other one leaves.
  const count = (mac?: string, project?: string) =>
    rows.filter((row) => (!mac || row.mac === mac) && (!project || row.project === project)).length;
  return (
    <View className="flex-row flex-wrap items-center gap-2 px-4 py-2">
      <SheetPicker
        label="Project"
        icon={Folder}
        all={{ label: 'All projects', count: count(filter.mac) }}
        choices={projectChoices(rows, filter.mac)}
        value={filter.project}
        onChange={(project) => onChange({ ...filter, project })}
      />
      {macs.length > 1 ? (
        <SheetPicker
          label="Mac"
          icon={Monitor}
          all={{ label: 'All Macs', count: count(undefined, filter.project) }}
          choices={macs.map((mac) => ({
            value: mac.id,
            label: mac.name,
            count: count(mac.id, filter.project),
          }))}
          value={filter.mac}
          onChange={(mac) => onChange({ ...filter, mac })}
        />
      ) : null}
      <Chip
        label="Unread"
        selected={filter.unreadOnly}
        onPress={() => onChange({ ...filter, unreadOnly: !filter.unreadOnly })}
      />
    </View>
  );
}

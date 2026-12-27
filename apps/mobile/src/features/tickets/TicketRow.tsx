import type { PhoneTicket } from '@mesa/core/phone';
import Activity from 'lucide-react-native/icons/activity';
import { ListRow } from '@/components/ListRow';
import { Icon } from '@/components/ui/icon';
import { Text } from '@/components/ui/text';
import { WorkMetadata } from '../work/WorkMetadata';
import { ticketDetail, ticketOwner } from './ticketText';

export function TicketRow({ ticket, onPress }: { ticket: PhoneTicket; onPress: () => void }) {
  return (
    <ListRow
      title={ticket.summary}
      accessibilityLabel={`${ticket.key}, ${ticket.summary}, ${ticket.status}, ${ticketDetail(ticket)}`}
      onPress={onPress}
    >
      <WorkMetadata reference={ticket.key} person={ticketOwner(ticket)} mine={ticket.mine}>
        {ticket.sessions.length ? (
          <>
            <Icon as={Activity} className="ml-1 size-3.5 text-state-working" />
            <Text className="text-sm text-state-working">{ticket.sessions.length} live</Text>
          </>
        ) : null}
      </WorkMetadata>
    </ListRow>
  );
}

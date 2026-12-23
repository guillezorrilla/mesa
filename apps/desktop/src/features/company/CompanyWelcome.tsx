import { useState } from 'react';
import { useOptional } from '@/lib/useCommand';
import { WelcomeDialog } from './WelcomeDialog';

/** The page about the company, once, on a Mac it manages. Closed unread, it comes back at the next start. */
export function CompanyWelcome({ onChanged }: { onChanged: () => void }) {
  const { data } = useOptional('company.welcome');
  const [closed, setClosed] = useState(false);
  if (closed || !data?.managed || data.seen) return null;
  return (
    <WelcomeDialog
      told={data}
      onRead={() => {
        setClosed(true);
        onChanged();
      }}
      onClose={() => setClosed(true)}
    />
  );
}

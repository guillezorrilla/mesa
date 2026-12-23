import { type ReactNode, useState } from 'react';
import { useOptional } from '@/lib/calls/useCommand';
import { WelcomeDialog } from './WelcomeDialog';

/**
 * The page about the company, once, on a Mac it manages, before `children`, which is another first
 * page. Closed unread, it comes back at the next start.
 */
export function CompanyWelcome(props: { onChanged: () => void; children?: ReactNode }) {
  const { data, error } = useOptional('company.welcome');
  const [closed, setClosed] = useState(false);
  if (!data && !error) return null;
  if (closed || !data?.managed || data.seen) return props.children;
  return (
    <WelcomeDialog
      told={data}
      onRead={() => {
        setClosed(true);
        props.onChanged();
      }}
      onClose={() => setClosed(true)}
    />
  );
}

import { Eye } from 'lucide-react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { RetryAlert } from '@/components/status/RetryAlert';
import { companyOf } from '@/features/organization/company';
import { ManagedList } from '@/features/organization/ManagedList';
import { listedKeys } from '@/features/organization/managedWords';
import { useCommand } from '@/lib/calls/useCommand';
import { PersonPage, personTitle } from '../welcome/PersonPage';
import { Caution } from './Caution';
import { Middle } from './Middle';

/** A person's first screen, drawn from the setup. No rule of it is in force. */
export function PreviewDialog(props: { team?: string; locks: boolean; onClose: () => void }) {
  const { locks, onClose } = props;
  const { data, error, refresh } = useCommand('company.preview', { team: props.team });
  const company = companyOf(data?.settings);
  const keys = listedKeys(data?.settings.managed ?? []);
  return (
    <ActionDialog
      testId="company-preview"
      title={data ? personTitle(data.screen.company, locks) : 'Preview'}
      description="What each person sees once, when they open Mesa."
      size="medium"
      finished
      submit={{ label: 'Close', testId: 'company-preview-close', disabled: false }}
      onSubmit={onClose}
      onCancel={onClose}
    >
      <Caution icon={Eye}>Preview. Nothing changed on this Mac.</Caution>
      {data ? (
        <PersonPage screen={data.screen} />
      ) : error ? (
        <RetryAlert
          title="The page could not be drawn"
          message={error.message}
          onRetry={() => void refresh()}
        />
      ) : (
        <Middle>Drawing it</Middle>
      )}
      {locks && company && keys.length > 0 && (
        <FoldGroup name="Locked in their Settings" count={keys.length} folded>
          <ManagedList company={company} keys={keys} />
        </FoldGroup>
      )}
    </ActionDialog>
  );
}

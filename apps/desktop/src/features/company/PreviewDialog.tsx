import { Eye } from 'lucide-react';
import { ActionDialog } from '@/components/ActionDialog';
import { FoldGroup } from '@/components/FoldGroup';
import { Muted } from '@/components/Muted';
import { companyOf } from '@/features/organization/company';
import { ManagedList } from '@/features/organization/ManagedList';
import { listedKeys } from '@/features/organization/managedWords';
import { useCommand } from '@/lib/useCommand';
import { Caution } from './Caution';
import { PersonPage, personTitle } from './PersonPage';

/** A person's first screen, drawn from the setup. No rule of it is in force. */
export function PreviewDialog(props: { team?: string; locks: boolean; onClose: () => void }) {
  const { locks, onClose } = props;
  const { data, error } = useCommand('company.preview', { team: props.team });
  const company = companyOf(data?.settings);
  const keys = listedKeys(data?.settings.managed ?? []);
  return (
    <ActionDialog
      testId="company-preview"
      title={data ? personTitle(data.screen.company, locks) : 'Preview'}
      description="What each person sees once, when they open Mesa."
      size="wide"
      finished
      submit={{ label: 'Close the preview', testId: 'company-preview-close', disabled: false }}
      onSubmit={onClose}
      onCancel={onClose}
    >
      <Caution icon={Eye}>Preview. Nothing changed on this Mac.</Caution>
      {data ? (
        <PersonPage screen={data.screen} locks={locks} />
      ) : (
        <Muted>{error?.message ?? 'Drawing it...'}</Muted>
      )}
      {locks && company && keys.length > 0 && (
        <FoldGroup name="Locked in their Settings" count={keys.length} folded>
          <ManagedList company={company} keys={keys} />
        </FoldGroup>
      )}
    </ActionDialog>
  );
}

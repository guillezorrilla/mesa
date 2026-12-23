import { Eye } from 'lucide-react';
import { ActionDialog } from '@/components/ActionDialog';
import { FoldGroup } from '@/components/FoldGroup';
import { Muted } from '@/components/Muted';
import { companyOf } from '@/features/organization/company';
import { ManagedList } from '@/features/organization/ManagedList';
import { listedKeys } from '@/features/organization/managedWords';
import { useCommand } from '@/lib/useCommand';
import { Caution } from './Caution';
import { CompanyWords } from './CompanyWords';

/** A person's first screen, drawn from the setup. No rule of it is in force. */
export function PreviewDialog({ team, onClose }: { team?: string; onClose: () => void }) {
  const { data, error } = useCommand('company.preview', { team });
  const company = companyOf(data?.settings);
  const keys = listedKeys(data?.settings.managed ?? []);
  return (
    <ActionDialog
      testId="company-preview"
      title={data ? `${data.screen.company} manages Mesa on this Mac` : 'Preview'}
      description="What each person sees once, when they open Mesa."
      size="wide"
      finished
      submit={{ label: 'Close the preview', testId: 'company-preview-close', disabled: false }}
      onSubmit={onClose}
      onCancel={onClose}
    >
      <Caution icon={Eye}>Preview. Nothing changed on this Mac.</Caution>
      {data ? (
        <CompanyWords screen={data.screen} press={data.screen.signIn ? 'Sign in' : 'Continue'} />
      ) : (
        <Muted>{error?.message ?? 'Drawing it...'}</Muted>
      )}
      {data?.screen.needs.recordKey && (
        <Muted size="xs">They also add the key you give them for the activity record, once.</Muted>
      )}
      {data?.screen.needs.shareKey && (
        <Muted size="xs">They also add the key you give them for your storage, once.</Muted>
      )}
      {company && keys.length > 0 && (
        <FoldGroup name="Locked in their Settings" count={keys.length} folded>
          <ManagedList company={company} keys={keys} />
        </FoldGroup>
      )}
    </ActionDialog>
  );
}

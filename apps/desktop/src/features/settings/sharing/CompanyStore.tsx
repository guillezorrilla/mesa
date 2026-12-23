import { Archive, Users } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { companyOnly, readers } from '@/features/sessions/share/shareWords';
import { useCommand } from '@/lib/calls/useCommand';
import { SetBy } from '../SetBy';
import { SettingRow } from '../SettingRow';
import { useSettings } from '../useSettings';
import type { Start } from './setup/useBucketSetup';

/** What the company decides of sharing: who opens a link, and where shares are, which may need this person's key. */
export function CompanyStore(props: { onSetUp: (start: Start) => void }) {
  const { company } = useSettings();
  const store = useCommand('share.store').data;
  if (!company) return null;
  const bucket = company.sets('sharing.bucket') ? store?.bucket : undefined;
  const where = company.sets('sharing.bucket')
    ? `${company.title}'s storage`
    : company.value('sharing.store') === 'own'
      ? 'Your own bucket'
      : "Mesa's store";
  const setup = store?.setup;
  const addKey = () => {
    if (!bucket) return;
    props.onSetUp({
      theirs: true,
      provider: setup?.provider ?? 'other',
      choice: {
        make: 'key',
        bucket: bucket.bucket,
        folder: bucket.prefix.replace(/\/$/, ''),
        ...(setup?.provider === 'r2' && setup.place ? { place: setup.place } : {}),
      },
    });
  };
  return (
    <>
      {companyOnly(company) && (
        <SettingRow
          icon={Users}
          title="Who can open a link"
          description="They open it in Mesa on their work Mac."
          keywords="share audience company"
          control={<SetBy value={readers('company', company)} />}
        />
      )}
      {(company.sets('sharing.store') || company.sets('sharing.bucket')) && (
        <SettingRow
          icon={Archive}
          title="Where shares are kept"
          description={
            company.value('sharing.store') === 'mesa'
              ? 'Links work for up to 30 days.'
              : 'Links work for up to 7 days.'
          }
          keywords="store bucket access key"
          control={<SetBy value={where} />}
        >
          {bucket && (
            <div className="flex items-center gap-3 border-t pt-3">
              <p className="min-w-0 flex-1 text-xs text-muted-foreground">
                {store?.key
                  ? 'Your key for it is in the Keychain.'
                  : `You need a key of your own for the bucket ${bucket.bucket} before you can share.`}
              </p>
              <Button
                size="sm"
                variant={store?.key ? 'ghost' : 'default'}
                data-testid="company-key"
                onClick={addKey}
              >
                {store?.key ? 'Replace the key' : 'Add your key'}
              </Button>
            </div>
          )}
        </SettingRow>
      )}
    </>
  );
}

import { Smartphone } from 'lucide-react';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import { useNow } from '@/lib/time/useNow';
import { describePairing } from '../../phone/describePairing';
import { PairingCodePanel } from '../../phone/PairingCodePanel';
import { usePhonePairing } from '../../phone/usePhonePairing';
import { SetBy } from '../SetBy';
import { SettingRow } from '../SettingRow';
import { SettingSection } from '../SettingSection';
import { useCompany } from '../useSettings';

/** Settings > Phone: pair the Mesa phone app by QR, see the pairing, and end it (ADR-0027). */
export function PhoneSettingsPanel() {
  const now = useNow();
  const { status, code, acting, pair, unpair } = usePhonePairing();
  const [unpairing, setUnpairing] = useState(false);
  const paired = status?.paired === true;
  const off = useCompany()?.value('phone.pairing') === false;
  return (
    <SettingSection
      id="pairing"
      title="Pairing"
      description="Pair one iPhone with this profile through Mesa's broker"
    >
      <SettingRow
        icon={Smartphone}
        title={paired ? 'Phone paired' : 'Phone'}
        description={describePairing(status, !!code, now)}
        keywords="phone iphone mobile pair qr push"
        control={
          // One paired before can still be let go.
          off && !paired ? (
            <SetBy value="Off" />
          ) : (
            <Button
              size="sm"
              variant={paired ? 'ghost' : 'secondary'}
              disabled={acting}
              onClick={paired ? () => setUnpairing(true) : pair}
            >
              {paired ? 'Unpair' : code ? 'New code' : 'Pair phone'}
            </Button>
          )
        }
      >
        {code && <PairingCodePanel code={code} />}
      </SettingRow>
      {unpairing && (
        <ActionDialog
          testId="unpair-phone"
          title="Unpair this phone?"
          description="It stops showing your sessions and getting their notifications. Pair it again with a new code."
          submit={{
            label: 'Unpair',
            testId: 'unpair-phone-sure',
            disabled: acting,
            variant: 'destructive',
          }}
          onSubmit={() => {
            setUnpairing(false);
            void unpair();
          }}
          onCancel={() => setUnpairing(false)}
        />
      )}
    </SettingSection>
  );
}

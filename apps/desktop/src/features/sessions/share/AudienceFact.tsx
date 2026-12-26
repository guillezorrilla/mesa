import type { ShareAudience } from '@mesa/core';
import { Users } from 'lucide-react';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import type { Company } from '@/features/organization/company';
import { SetByLine } from '@/features/settings/SetBy';
import { ShareFact } from './ShareFact';
import { companyOnly, readers } from './shareWords';

/** Who can open a share: a menu, or who decided it. Only for a Mac whose company has a key. */
export function AudienceFact(props: {
  company: Company;
  audience: ShareAudience;
  /** It goes to a server the page in a browser does not read. */
  ownServer: boolean;
  disabled: boolean;
  onPick: (audience: ShareAudience) => void;
  /** Opens the company's page. */
  onShow: () => void;
}) {
  const { company, audience } = props;
  if (companyOnly(company))
    return (
      <ShareFact
        icon={Users}
        title="Who can open it"
        detail={`${readers('company', company)}, in Mesa on their work Mac`}
        control={<SetByLine name={company.name} show={props.onShow} />}
      />
    );
  return (
    <ShareFact
      icon={Users}
      title="Who can open it"
      detail={
        audience === 'company'
          ? 'In Mesa on their work Mac'
          : props.ownServer
            ? 'In Mesa, not in a browser'
            : 'In a browser or in Mesa'
      }
      control={
        <NativeSelect
          aria-label="Who can open it"
          data-testid="share-audience"
          size="sm"
          value={audience}
          disabled={props.disabled}
          onChange={(event) => props.onPick(event.target.value as ShareAudience)}
        >
          {(['company', 'link'] as const).map((who) => (
            <NativeSelectOption key={who} value={who}>
              {readers(who, company)}
            </NativeSelectOption>
          ))}
        </NativeSelect>
      }
    />
  );
}

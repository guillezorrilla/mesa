import type { CompanyPartId, CompanySetup } from '@mesa/core';
import { Library, LogIn, type LucideIcon, ScrollText, Share2, ShieldCheck } from 'lucide-react';
import { useState } from 'react';
import { Muted } from '@/components/Muted';
import { CheckRows } from '../CheckRows';
import { GuideField } from '../GuideField';
import { GuideStep } from '../GuideStep';
import type { CompanyGuide } from '../useCompanyGuide';

const ICONS: Record<CompanyPartId, LucideIcon> = {
  rules: ShieldCheck,
  sharing: Share2,
  'sign-in': LogIn,
  record: ScrollText,
  library: Library,
};

/** Whose setup it is, and what of it is wanted. */
export function PartsStep({ guide, setup }: { guide: CompanyGuide; setup: CompanySetup }) {
  const [name, setName] = useState(setup.name);
  const [on, setOn] = useState(setup.parts.filter((part) => part.picked).map((part) => part.id));
  return (
    <GuideStep
      guide={guide}
      title="What do you want to set up?"
      given={[name, on]}
      fields={['name']}
      disabled={on.length === 0}
      onSubmit={() => void guide.pick(name, on)}
    >
      <GuideField
        field="name"
        label="Company name"
        placeholder="Larkfield"
        maxLength={60}
        value={name}
        onValue={setName}
        wrong={guide.wrong}
      />
      <CheckRows
        label="Parts"
        rows={setup.parts.map(({ id, title, about }) => ({
          id,
          title,
          line: about,
          icon: ICONS[id],
        }))}
        on={on}
        onChange={setOn}
      />
      <Muted size="xs">
        The first four need device management, such as Jamf or Intune, and only whoever runs that
        can change them. You can add or remove parts later.
      </Muted>
    </GuideStep>
  );
}

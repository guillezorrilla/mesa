import type { CompanySetup } from '@mesa/core';
import { useState } from 'react';
import { GuideField } from '../GuideField';
import { Question } from '../Question';
import type { CompanyGuide } from '../useCompanyGuide';

/** The company's name, as its people read it. */
export function CompanyStep({ guide, setup }: { guide: CompanyGuide; setup: CompanySetup }) {
  const [name, setName] = useState(setup.name);
  return (
    <Question
      guide={guide}
      title="What is your company called?"
      why="Your people see this name in Mesa."
      given={name}
      fields={['name']}
      next="Continue"
      disabled={!name.trim()}
      onNext={() => void guide.name(name).then((next) => next && guide.next(next))}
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
    </Question>
  );
}

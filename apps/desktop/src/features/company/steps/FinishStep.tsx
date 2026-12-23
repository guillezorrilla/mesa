import type { CompanyFile, CompanyPart, CompanySetup } from '@mesa/core';
import { Eye, FileCog, KeyRound } from 'lucide-react';
import { useState } from 'react';
import { ExternalLink } from '@/components/ExternalLink';
import { Muted } from '@/components/Muted';
import { NumberedStep } from '@/components/NumberedStep';
import { StepFoot } from '@/components/StepFoot';
import { Button } from '@/components/ui/button';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { useAct } from '@/lib/useAct';
import { useCall } from '@/lib/useCommand';
import { Caution } from '../Caution';
import { PreviewDialog } from '../PreviewDialog';
import { StepTitle } from '../StepTitle';
import { TeamFiles } from '../TeamFiles';
import type { CompanyGuide } from '../useCompanyGuide';
import { LibraryAccess } from './LibraryAccess';

const listed = (items: readonly string[]) =>
  new Intl.ListFormat('en', { type: 'conjunction' }).format(items);

/** Whether the guide tries `part` for real. */
const isTried = ({ id, answers }: CompanyPart) =>
  id === 'sharing' ? answers['sharing.store'] === 'own' : id !== 'rules';

/** The file for device management: seen first, saved, then uploaded with the product's own steps. */
export function FinishStep(props: {
  guide: CompanyGuide;
  setup: CompanySetup;
  team?: string;
  onTeam: (team: string | undefined) => void;
  onClose: () => void;
}) {
  const { guide, setup, team } = props;
  const call = useCall();
  const { acting, act } = useAct();
  const [preview, setPreview] = useState(false);
  const [chosen, setChosen] = useState(setup.product ?? '');
  const [saved, setSaved] = useState<CompanyFile>();
  const [refused, setRefused] = useState<string>();
  const product = setup.products.find(({ id }) => id === chosen);
  const picked = setup.parts.filter((part) => part.picked);
  const has = (id: string) => picked.some((part) => part.id === id);
  const untried = picked.filter((part) => !part.passed && isTried(part)).map(({ title }) => title);
  const nobody = has('record') && !has('sign-in') && product && !product.namesPeople;
  const save = () =>
    act(async () => {
      setRefused(undefined);
      const file = await call('company.file', { team, product: chosen });
      if (file.ok) setSaved(file.data);
      else setRefused(file.error.message);
      return undefined;
    });
  return (
    <div className="grid gap-4">
      <StepTitle>Give it to your Macs</StepTitle>
      <ol className="grid gap-5">
        <NumberedStep
          n={1}
          title="See it first"
          line="Look at Mesa as your people will. It changes nothing."
        >
          <div>
            <Button
              type="button"
              size="sm"
              variant="outline"
              data-testid="company-preview-open"
              onClick={() => setPreview(true)}
            >
              <Eye aria-hidden /> Preview
            </Button>
          </div>
        </NumberedStep>
        <NumberedStep
          n={2}
          title="Save the file"
          done={saved !== undefined}
          action={
            <div className="w-52">
              <NativeSelect
                aria-label="Your device management"
                size="sm"
                value={chosen}
                disabled={acting}
                onChange={(event) => {
                  setChosen(event.target.value);
                  setSaved(undefined);
                }}
              >
                <NativeSelectOption value="" disabled hidden>
                  Device management...
                </NativeSelectOption>
                {setup.products.map(({ id, name }) => (
                  <NativeSelectOption key={id} value={id}>
                    {name}
                  </NativeSelectOption>
                ))}
              </NativeSelect>
            </div>
          }
        >
          <div className="flex items-center gap-3 rounded-lg border px-4 py-3">
            <FileCog aria-hidden className="size-4 shrink-0 text-muted-foreground" />
            <div className="min-w-0 flex-1 text-sm">
              <p className="truncate">
                Mesa for {setup.name}
                {team && ` (${team})`}.mobileconfig
              </p>
              <Muted size="xs" data-testid="company-file-said">
                {saved
                  ? 'Saved in Downloads. Mesa read it back and found no mistakes.'
                  : product
                    ? `${listed(picked.map(({ title }) => title))}.`
                    : 'Pick your device management first.'}
              </Muted>
            </div>
            <Button
              type="button"
              size="sm"
              variant={saved ? 'outline' : 'default'}
              data-testid="company-save"
              disabled={acting || !product}
              onClick={() => void save()}
            >
              {saved ? 'Save again' : 'Save'}
            </Button>
          </div>
          {refused && (
            <p role="alert" className="text-destructive text-sm">
              {refused}
            </p>
          )}
          {untried.length > 0 && (
            <Caution>
              Not tested: {listed(untried)}. A mistake there shows only on your people's Macs. Go
              back to test it.
            </Caution>
          )}
          {setup.secret && <Caution icon={KeyRound}>{setup.secret}</Caution>}
          {nobody && (
            <Caution>
              {product.name} does not say who uses a Mac, so the record will not say who did what.
              To have names in it, add the sign-in.
            </Caution>
          )}
        </NumberedStep>
        <NumberedStep n={3} title="Upload it">
          {product ? (
            <>
              <ul className="grid gap-1 text-muted-foreground text-sm">
                {product.steps.map((step) => (
                  <li key={step}>{step}</li>
                ))}
              </ul>
              {product.guide && (
                <p className="text-sm">
                  <ExternalLink href={product.guide}>{product.name}'s own guide</ExternalLink>
                </p>
              )}
            </>
          ) : (
            <Muted>The steps show here once you picked it.</Muted>
          )}
        </NumberedStep>
        {has('library') && (
          <NumberedStep n={4} title="Give your people access to the library">
            <LibraryAccess />
          </NumberedStep>
        )}
      </ol>
      <Muted size="xs" data-testid="company-untested">
        Not tried for real yet: {setup.untested.join(', ')}. Try it on one Mac first.
      </Muted>
      <TeamFiles setup={setup} team={team} onTeam={props.onTeam} onRemoved={guide.refresh} />
      <StepFoot onBack={guide.back} next="Done" onNext={props.onClose} quiet={!saved} />
      {preview && <PreviewDialog team={team} onClose={() => setPreview(false)} />}
    </div>
  );
}

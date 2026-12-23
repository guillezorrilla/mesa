import type { CompanyFile, CompanyPart, CompanySetup } from '@mesa/core';
import { KeyRound } from 'lucide-react';
import { useState } from 'react';
import { ExternalLink } from '@/components/ExternalLink';
import { Muted } from '@/components/Muted';
import { NumberedStep } from '@/components/NumberedStep';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { useCommand } from '@/lib/useCommand';
import { Caution } from '../Caution';
import { CopyMessage, MessageToSend } from '../MessageToSend';
import { Question } from '../Question';
import { TeamFiles } from '../TeamFiles';
import type { CompanyGuide } from '../useCompanyGuide';

const listed = new Intl.ListFormat('en', { type: 'conjunction' });
/** Whoever sets it up may not know; the person the message goes to does. */
const UNKNOWN = 'unknown';

/** Whether the guide tries `part` for real. */
const isTried = ({ id, answers }: CompanyPart) =>
  id === 'sharing' ? answers['sharing.store'] === 'own' : id === 'sign-in' || id === 'record';

type Props = {
  guide: CompanyGuide;
  setup: CompanySetup;
  onTeam: (team: string | undefined) => void;
};

/** The file for the app that manages the Macs, with a message for whoever looks after it. */
export function MacsStep(props: Props) {
  const { guide, setup } = props;
  if (setup.locks) return <FileForMacs {...props} />;
  return (
    <Question
      guide={guide}
      title="Your Macs need nothing"
      why="You only share skills, so there are no rules to turn on."
      next="Continue"
      onNext={() => void guide.sent('macs').then((next) => next && guide.next(next))}
    />
  );
}

function FileForMacs({ guide, setup, onTeam }: Props) {
  const { team } = guide;
  const [chosen, setChosen] = useState(setup.product ?? UNKNOWN);
  const [saved, setSaved] = useState<CompanyFile>();
  const [copied, setCopied] = useState(false);
  const message = useCommand('company.message', { team, product: chosen });
  const product = setup.products.find(({ id }) => id === chosen);
  const picked = setup.parts.filter((part) => part.picked);
  const has = (id: string) => picked.some((part) => part.id === id);
  const untried = picked.filter((part) => !part.passed && isTried(part)).map(({ title }) => title);
  const nobody = saved && !saved.namesPeople && has('record') && !has('sign-in');
  const sent = setup.steps.some(({ id, state }) => id === 'macs' && state === 'done');
  const save = async () => {
    const file = await guide.run('company.file', { team, product: chosen });
    if (file) setSaved(file);
  };
  const ready = sent || copied;
  return (
    <Question
      guide={guide}
      wide
      title="Turn it on for your Macs"
      why="Your rules start to work when one file is added to the app that manages your Macs. Send this to the person who looks after it."
      next="Continue"
      quiet={!ready}
      disabled={!ready}
      onNext={() =>
        copied ? void guide.sent('macs').then((next) => next && guide.next(next)) : guide.next()
      }
      note={!ready && (saved ? 'Copy the message to go on.' : 'Save the file to go on.')}
    >
      <MessageToSend text={message.data?.message}>
        <li className="grid gap-2">
          <Label htmlFor="company-product">Your Macs are managed with</Label>
          <NativeSelect
            id="company-product"
            value={chosen}
            onChange={(event) => {
              setChosen(event.target.value);
              setSaved(undefined);
              setCopied(false);
            }}
          >
            <NativeSelectOption value={UNKNOWN}>I don't know</NativeSelectOption>
            {setup.products.map(({ id, name }) => (
              <NativeSelectOption key={id} value={id}>
                {id === 'other' ? 'Something else' : name}
              </NativeSelectOption>
            ))}
          </NativeSelect>
          {product?.guide && (
            <p className="text-sm">
              <ExternalLink href={product.guide}>{product.name}'s own guide</ExternalLink>
            </p>
          )}
        </li>
        <NumberedStep n={1} title="Save the file" done={saved !== undefined}>
          <div>
            <Button
              type="button"
              variant={saved ? 'outline' : 'default'}
              data-testid="company-save"
              onClick={() => void save()}
            >
              {saved ? 'Save it again' : 'Save the file'}
            </Button>
          </div>
          {saved && <Muted>It is in Downloads.</Muted>}
        </NumberedStep>
        <NumberedStep n={2} title="Send it with this message" done={copied}>
          <CopyMessage
            text={message.data?.message}
            disabled={!saved}
            copied={copied}
            onCopied={() => setCopied(true)}
          />
          {copied && <Muted>Paste it, and attach the file.</Muted>}
        </NumberedStep>
      </MessageToSend>
      {untried.length > 0 && (
        <Caution>
          Not tested: {listed.format(untried)}. A mistake there shows only on your people's Macs.
        </Caution>
      )}
      {setup.secret && <Caution icon={KeyRound}>{setup.secret} Send it privately.</Caution>}
      {nobody && (
        <Caution>
          The record will not say who did what. To have names in it, add the work sign-in.
        </Caution>
      )}
      <Muted size="xs" data-testid="company-untested">
        Nobody has tried this for real yet: {setup.untested.join(', ')}. Try it on one Mac first.
      </Muted>
      <TeamFiles setup={setup} team={team} onTeam={onTeam} onRemoved={guide.refresh} />
    </Question>
  );
}

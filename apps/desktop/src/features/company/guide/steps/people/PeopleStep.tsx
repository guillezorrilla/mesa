import type { CompanySetup } from '@mesa/core';
import { useState } from 'react';
import { NumberedStep } from '@/components/steps/NumberedStep';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';
import { useCommand } from '@/lib/calls/useCommand';
import { CopyMessage, MessageToSend } from '../../MessageToSend';
import { Question } from '../../Question';
import type { CompanyGuide } from '../../useCompanyGuide';
import { GiveAccess } from './GiveAccess';

type Shared = NonNullable<CompanySetup['library']>;

/** Who gets the shared skills, and the one message to send to all. */
export function PeopleStep({ guide, setup }: { guide: CompanyGuide; setup: CompanySetup }) {
  const shares = setup.parts.some(({ id, picked }) => id === 'library' && picked);
  const library = (shares && setup.library) || undefined;
  const status = useCommand('library.status').data;
  const [added, setAdded] = useState(false);
  const [copied, setCopied] = useState(false);
  const text = setup.messages?.people;
  // GitHub lets Mesa do it, for the library this Mac is in; any other way is on the host's own page.
  const here =
    library?.host === 'GitHub' &&
    status?.joined === true &&
    status.way !== 'signed' &&
    status.host === 'GitHub' &&
    status.repository === library.repository;
  const gave = !library || here || added;
  const sent = setup.steps.some(({ id, state }) => id === 'people' && state === 'done');
  const ready = (sent || copied) && (gave || sent);
  return (
    <Question
      guide={guide}
      wide
      title="Invite your people"
      why={`One link gets them Mesa${library ? ' and your shared skills' : ''}.${setup.locks ? ' Send it once the file is on your Macs.' : ''}`}
      next="Finish"
      disabled={!ready}
      onNext={() => (copied ? void guide.onward(guide.sent('people')) : guide.go('end'))}
      note={
        !ready &&
        (gave ? 'Copy the message to finish.' : `Add your people on ${library?.host} to finish.`)
      }
    >
      <MessageToSend text={text}>
        {library && status && (
          <NumberedStep
            n={1}
            title={here ? 'Who gets the shared skills' : 'Give them the shared skills'}
            done={added}
          >
            {here ? (
              <GiveAccess />
            ) : (
              <AccessPage library={library} added={added} onAdded={setAdded} />
            )}
          </NumberedStep>
        )}
        <NumberedStep n={library ? 2 : 1} title="Send this message" done={copied}>
          <CopyMessage text={text} copied={copied} onCopied={() => setCopied(true)} />
        </NumberedStep>
      </MessageToSend>
    </Question>
  );
}

/** Where a host lets people in on its own page, and the admin's word that they did. */
function AccessPage(props: { library: Shared; added: boolean; onAdded: (added: boolean) => void }) {
  const { host, access } = props.library;
  const [opened, setOpened] = useState(false);
  return (
    <>
      <Muted>
        {host} lets people in on its own page. Add a person or a group there, by name or work email.
        "Read" is enough to use the skills.
        {host === 'GitHub' &&
          ' In a personal account GitHub always gives the right to change them too.'}
      </Muted>
      <div>
        <Button asChild variant={opened ? 'outline' : 'default'}>
          <a
            href={access}
            target="_blank"
            rel="noopener noreferrer"
            data-testid="access-page"
            onClick={() => setOpened(true)}
          >
            Open the access page
          </a>
        </Button>
      </div>
      {opened && (
        <Label className="flex items-center gap-3 rounded-lg border px-4 py-3 font-normal">
          <Checkbox
            data-testid="access-added"
            checked={props.added}
            onCheckedChange={(on) => props.onAdded(on === true)}
          />
          I added them on {host}
        </Label>
      )}
    </>
  );
}

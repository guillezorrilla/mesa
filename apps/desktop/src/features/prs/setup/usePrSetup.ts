import type { PrSetupRow } from '@mesa/core';
import type { PR_CLIS } from '@mesa/core/browser';
import { useState } from 'react';
import { useToast } from '@/components/status/Toast';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useCall, useCommand, useRun } from '@/lib/calls/useCommand';
import { useSharedPrs } from '../usePrs';

type PrCli = (typeof PR_CLIS)[keyof typeof PR_CLIS]['cli'];

/**
 * Where `project` stands in connecting its PR provider, and the steps that move it on: install the
 * CLI, run a command in a terminal session shown through `onSession`, and check by listing its PRs.
 */
export function usePrSetup(project: string, onSession: (id: string) => void) {
  const setup = useCommand('prs.setup', { project });
  const shared = useSharedPrs();
  const call = useCall();
  const run = useRun();
  const toast = useToast();
  const { clipboard } = usePlatform();
  const [busy, setBusy] = useState(false);
  const [noBrew, setNoBrew] = useState(false);
  // Opened, not proven: `twg whoami` cannot see the Bitbucket token, so Check is the proof.
  const [connected, setConnected] = useState(false);
  const [checked, setChecked] = useState<'ok' | string>();
  const row: PrSetupRow | undefined = setup.data?.find((r) => r.project === project);
  /** A terminal session in the project that runs `command`, shown to finish it there. */
  const inTerminal = async (command: string) => {
    const opened = await run('sessions.open', {
      project,
      terminal: true,
      run: command,
    });
    if (!opened) return false;
    onSession(opened.id);
    return true;
  };
  const connectIn = async (command: string) => setConnected(await inTerminal(command));
  const copy = async (text: string) => {
    await clipboard.write(text);
    toast('Command copied', 'confirmation');
  };
  const install = async (cli: PrCli) => {
    setBusy(true);
    const result = await call('doctor.install', { name: cli });
    setBusy(false);
    if (result.ok) return void setup.refresh();
    if (result.error.code === 'not_found') setNoBrew(true);
    else toast(result.error.message);
  };
  // Listing the project is the proof: its blocked row or read problem says what is still missing.
  const check = async (cli: PrCli) => {
    setBusy(true);
    const list = await call('prs', { project });
    setBusy(false);
    if (!list.ok) return setChecked(list.error.message);
    const problem = list.data.problems[0]?.reason;
    const blocked = list.data.blocked[0];
    if (blocked) return setChecked(`${cli} is ${blocked.state}`);
    if (problem) return setChecked(problem);
    setChecked('ok');
    void shared?.list.refresh();
  };
  return {
    setup,
    row,
    busy,
    noBrew,
    connected,
    checked,
    inTerminal,
    connectIn,
    copy,
    install,
    check,
  };
}

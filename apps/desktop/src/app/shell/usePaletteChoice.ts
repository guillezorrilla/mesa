import type { SavedPrompt } from '@mesa/core';
import type { SearchHit } from '@mesa/core/browser';
import type { RefObject } from 'react';
import { warningOf } from '@/components/status/Toast';
import type { useBots } from '@/features/bots/useBots';
import type { SettingsCategory } from '@/features/settings/categories';
import { useOpenInObsidian } from '@/features/vault/obsidian/useOpenInObsidian';
import type { useAct } from '@/lib/calls/useAct';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import { paletteView } from '../navigation/navigation';
import type { SessionRequests } from './useSessionRequests';

/** Does what a hit chosen in the command palette names. */
export function usePaletteChoice(props: {
  view: WorkspaceView;
  navigate: (view: WorkspaceView) => void;
  act: ReturnType<typeof useAct>['act'];
  prompts: readonly SavedPrompt[] | undefined;
  requests: SessionRequests;
  bots: ReturnType<typeof useBots>;
  openSettings: (category: SettingsCategory) => void;
  onNewSession: () => void;
  profileMenu: RefObject<HTMLDetailsElement | null>;
}) {
  const { view, navigate, act, prompts, requests, bots, openSettings, profileMenu } = props;
  const { openVault } = useOpenInObsidian();
  return (hit: SearchHit) => {
    // Before the fixed hits, whose ids a bot may have for its name.
    if (hit.kind === 'bot') return void bots.openChat(hit.id);
    const target = paletteView(hit);
    if (hit.kind === 'prompt' && view.kind === 'session') {
      const saved = prompts?.find((prompt) => prompt.name === hit.id);
      if (saved) requests.insertPrompt({ session: view.id, text: saved.text });
    } else if (target) navigate(target);
    else if (hit.id === 'new-session') props.onNewSession();
    else if (hit.id === 'share-session') {
      if (view.kind === 'session') requests.shareSession(view.id);
    } else if (hit.id === 'open-file') requests.askFile({});
    else if (hit.id === 'new-bot') bots.openDialog({ kind: 'new' });
    else if (hit.id === 'smarter-decisions') openSettings('decisions');
    else if (hit.id === 'open-vault') {
      void act(async () => warningOf(await openVault()));
    } else if (hit.id === 'profile') {
      if (profileMenu.current) profileMenu.current.open = true;
      profileMenu.current?.querySelector('summary')?.focus();
    }
  };
}

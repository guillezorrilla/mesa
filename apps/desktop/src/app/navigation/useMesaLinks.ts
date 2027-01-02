import {
  isAppShareLink,
  isLibraryInvitation,
  parseBotUri,
  parseFileUri,
  parseSessionUri,
  repositoryUrl,
  UPDATE_LINK,
} from '@mesa/core/browser';
import { useEffect, useEffectEvent, useLayoutEffect, useRef, useState } from 'react';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useCall } from '@/lib/calls/useCommand';
import { type BotDestination, botDestination } from './botDestination';

/** The existing native dispatcher: startup links wait for this bridge's active profile. */
export function useMesaLinks(actions: {
  session: (id: string) => void;
  /** Opens a file on its project's page, which reads it only from the project's own folders. */
  file: (file: NonNullable<ReturnType<typeof parseFileUri>>) => void;
  /** Opens a bot's chat as it is, its settings, a group or an item. */
  bot: (to: Exclude<BotDestination, { gone: string }>) => void;
  clone: (url: string) => void;
  /** Shows the share a link names; nothing starts from it until the person says so. */
  share: (link: string) => void;
  /** Shows whose library an invitation leads to; nothing is joined until the person says so. */
  library: (invitation: string) => void;
  profileChanged: () => void;
}): string | undefined {
  const { deepLinks } = usePlatform();
  const call = useCall();
  const openSession = useEffectEvent(actions.session);
  const openFile = useEffectEvent(actions.file);
  const openBot = useEffectEvent(actions.bot);
  const openClone = useEffectEvent(actions.clone);
  const openShare = useEffectEvent(actions.share);
  const openLibrary = useEffectEvent(actions.library);
  const previous = useRef(call);
  useLayoutEffect(() => {
    if (previous.current !== call) {
      previous.current = call;
      actions.profileChanged();
    }
  });
  const [feedback, setFeedback] = useState<{ call: typeof call; text?: string }>();
  useEffect(() => {
    let active = true;
    let loading = true;
    let profile: string | undefined;
    let request = 0;
    const pending: string[] = [];
    const current = () => active && previous.current === call;
    const explain = (text?: string) => {
      if (current()) setFeedback({ call, text });
    };
    const open = async (urls: string[]) => {
      for (const url of urls) {
        // The update link is the updater's, in Rust (`mesa update install`).
        if (!current() || !url.startsWith('mesa:') || url === UPDATE_LINK) continue;
        const session = parseSessionUri(url);
        const file = parseFileUri(url);
        const bot = parseBotUri(url);
        const target = session ?? file ?? bot;
        const what = bot ? 'bot' : file ? 'file' : 'session';
        if (target && loading) {
          pending.push(url);
          continue;
        }
        const version = ++request;
        if (target) {
          if (!profile) {
            explain(`Cannot read the active profile. Open the ${what} from its profile.`);
            continue;
          }
          if (target.profile !== undefined && target.profile !== profile) {
            explain(
              `This ${what} link belongs to profile ${target.profile}. Open Mesa in that profile.`,
            );
            continue;
          }
          if (file) {
            explain();
            openFile(file);
          } else if (bot) {
            const to = await botDestination(call, bot);
            if (!current() || version !== request) continue;
            explain('gone' in to ? to.gone : undefined);
            if (!('gone' in to)) openBot(to);
          } else if (session) {
            const result = await call('sessions.show', { id: session.id });
            if (!current() || version !== request) continue;
            if (result.ok && result.data.id === session.id) {
              explain();
              openSession(session.id);
            } else explain(`Session ${session.id} is unavailable in the active profile.`);
          }
        } else if (isAppShareLink(url)) {
          explain();
          openShare(url);
        } else if (isLibraryInvitation(url)) {
          explain();
          openLibrary(url);
        } else {
          try {
            repositoryUrl(url); // The clone owner's validation stays authoritative.
            explain();
            openClone(url);
          } catch {
            explain('Invalid Mesa link. Open the session or project from Mesa.');
          }
        }
      }
    };
    void call('profile.get').then((result) => {
      if (!current()) return;
      loading = false;
      profile = result.ok ? result.data.profile : undefined;
      void open(pending.splice(0));
    });
    let stop: (() => void) | undefined;
    void deepLinks
      .onOpen((urls) => void open(urls))
      .then((unlisten) => {
        if (!current()) {
          unlisten();
          return;
        }
        stop = unlisten;
        void deepLinks.current().then((urls) => {
          if (urls) void open(urls);
        });
      });
    return () => {
      active = false;
      stop?.();
    };
  }, [deepLinks, call]);
  return feedback?.call === call ? feedback.text : undefined;
}

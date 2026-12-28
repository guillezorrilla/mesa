/** When Slack was not listened to. */
export type SlackGap = {
  from: string;
  to: string;
  /** So long that mentions sent in it may not have arrived. */
  missed?: boolean;
};

/** The long gaps one notice tells of. */
export type SlackMissed = { first: SlackGap; last: SlackGap; count: number };

/** `mesa slack status`: whether Slack is connected, its tokens work and it is listened to. */
export type SlackStatus =
  | { connected: false; status: 'disconnected' }
  | {
      connected: true;
      status: 'connected' | 'needs-reconnect';
      team: { id: string; name: string; url: string };
      /** The app's own member; its name only while Slack takes the token. */
      bot: { id: string; name?: string };
      /** The person's own member id. */
      me: string;
      /** Whether those on the list can ask; the person always can. */
      asks: boolean;
      askers: string[];
      /** Whether the listener's LaunchAgent is there. */
      installed: boolean;
      listening: boolean;
      /** Why the listener ended for good. */
      stopped?: { at: string; reason: string };
      /** When it last said it is connected; none until a listener just started has. */
      lastHello?: string;
      /** When the last mention came. */
      lastEvent?: string;
      lastGap?: SlackGap;
      /** The bot asked when a mention names none. */
      defaultBot?: string;
      error?: string;
    };

/** Someone in the workspace, with their name there when Slack gives it. */
export type SlackPerson = { id: string; name?: string };

export type SlackAskers = { me: SlackPerson; askers: SlackPerson[]; asks: boolean };

/** What a bot was asked from Slack: never its words. */
export type SlackAsk = {
  id: string;
  at: string;
  state: 'queued' | 'sent' | 'answered' | 'failed';
  bot: string | null;
  user: SlackPerson;
  channel: { id: string; url: string };
  /** The session its thread has now, once a bot answers there. */
  threadSession?: string;
  /** Why it failed, in Mesa's word or Slack's code. */
  error?: string;
};

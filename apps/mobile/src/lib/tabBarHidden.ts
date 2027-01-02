/** The screens with a bar pinned where the floating tab bar would sit, by route. */
const BAR_SCREENS = new Set([
  'agents/[id]',
  'agents/bots/[bot]',
  'agents/bots/chat/[bot]',
  'agents/bots/groups/[group]',
  'agents/bots/items/[item]',
  'agents/diff',
  'agents/quote',
  'agents/start',
]);

/**
 * Whether the tab bar hides for the route `segments` (expo-router's useSegments): on a session's
 * screen (its reply bar), on a bot (Open chat), its new chat, its group or its item (their
 * own bars), on a diff or a quote (their note form), on the new session form (its
 * Start bar), as Messages hides it in a chat.
 */
export const tabBarHidden = (segments: readonly string[]) => BAR_SCREENS.has(segments.join('/'));

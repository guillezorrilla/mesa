/**
 * Whether `text` has the form of an invitation to a Company library. The CLI checks it again, and nothing
 * is joined before the person says so.
 */
export const isLibraryInvitation = (text: string): boolean =>
  /^mesa:\/\/library#[\w-]{1,4096}$/.test(text);

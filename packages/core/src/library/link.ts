/**
 * Whether `text` has the form of an invitation to a Company library: the link that opens Mesa, or the page
 * of it on Mesa's site. The CLI checks it again, and nothing is joined before the person says so.
 */
export const isLibraryInvitation = (text: string): boolean =>
  /^(mesa:\/\/library|https:\/\/mesaai\.dev\/join)#[\w-]{1,4096}$/.test(text);

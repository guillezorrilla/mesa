/** Branch names on a commit, without HEAD, a remote's HEAD or tags; local and remote stay apart. */
export const branchRefs = (refs: string[]) =>
  refs
    .filter((ref) => ref !== 'HEAD' && !ref.endsWith('/HEAD') && !ref.startsWith('tag: '))
    .map((ref) => ref.replace(/^HEAD -> /, ''));

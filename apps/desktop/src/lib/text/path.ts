/** The last part of `path`: a file's or a folder's own name. */
export const nameOf = (path: string) => path.slice(path.lastIndexOf('/') + 1);

/** The folder `path` is in, empty at the top. */
export const parentOf = (path: string) => path.slice(0, Math.max(path.lastIndexOf('/'), 0));

/** Whether `path` is `folder` itself, or somewhere in it. */
export const isIn = (path: string, folder: string) =>
  path === folder || path.startsWith(`${folder}/`);

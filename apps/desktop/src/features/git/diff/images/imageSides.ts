import type { DiffFile } from '../diffFiles';

/**
 * Where the two sides of a changed image are read: the checkout, and the commit each side is at
 * (`:index` for what is staged); no `after`: the file as it is on the disk.
 */
export type ImageSource = {
  project: string;
  checkout?: string;
  before: string;
  after?: string;
};

export const isImage = (path: string) => /\.(png|jpe?g|gif|webp|svg)$/i.test(path);

/** The sides a changed image has, each as `files.show` takes it. */
export function imageSides(file: DiffFile, source: ImageSource) {
  const at = { project: source.project, checkout: source.checkout };
  const isNew = file.status === 'A' || file.status === '?';
  return {
    before: isNew ? undefined : { ...at, path: file.oldPath ?? file.path, rev: source.before },
    after:
      file.status === 'D'
        ? undefined
        : { ...at, path: file.path, ...(source.after ? { rev: source.after } : {}) },
  };
}
export type ImageSide = NonNullable<ReturnType<typeof imageSides>['after']>;

/**
 * How a row and the head over it are laid out where the list is too narrow for a title beside its
 * facts: the title and the button on a line, and under it the facts, each under its column's name.
 */
export const NARROW = {
  row: '@max-5xl:grid @max-5xl:grid-cols-[minmax(0,1.5fr)_repeat(3,minmax(0,1fr))_11.5rem]',
  subject: '@max-5xl:col-span-4',
  step: '@max-5xl:col-start-5 @max-5xl:row-start-1 @max-5xl:self-center',
  /** In line with the title, past the avatar. */
  firstFact: '@max-5xl:pl-13',
  fact: '@max-5xl:row-start-2 @max-5xl:pt-0',
} as const;

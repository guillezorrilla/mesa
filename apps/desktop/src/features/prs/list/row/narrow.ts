/**
 * How a row and the head over it are laid out where the list is too narrow for a title beside its
 * facts: the title and the button on a line, and under it the facts, each under its column's name.
 */
export const NARROW = {
  row: '@max-[77rem]:grid @max-[77rem]:grid-cols-[minmax(0,1.5fr)_repeat(4,minmax(0,1fr))_11.5rem]',
  subject: '@max-[77rem]:col-span-5',
  step: '@max-[77rem]:col-start-6 @max-[77rem]:row-start-1 @max-[77rem]:self-center',
  /** In line with the title, past the avatar. */
  firstFact: '@max-[77rem]:pl-13',
  fact: '@max-[77rem]:row-start-2 @max-[77rem]:pt-0',
} as const;

/**
 * How a row and the head over it are laid out where the list is too narrow for a title beside its
 * facts: the title and the button on a line, and under it the facts, each under its column's name.
 */
export const NARROW = {
  row: '@max-[68rem]:grid @max-[68rem]:grid-cols-[minmax(0,1.5fr)_repeat(3,minmax(0,1fr))_11.5rem]',
  subject: '@max-[68rem]:col-span-4',
  step: '@max-[68rem]:col-start-5 @max-[68rem]:row-start-1 @max-[68rem]:self-center',
  /** In line with the title, past the avatar. */
  firstFact: '@max-[68rem]:pl-13',
  fact: '@max-[68rem]:row-start-2 @max-[68rem]:pt-0',
} as const;

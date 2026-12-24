import { Fragment } from 'react';
import { FileLink } from './FileLink';
import { PATHS } from './isPath';

/** `text` with each file it names as a link. */
export function PathText(props: { text: string }) {
  return props.text.split(PATHS).map((part, index) => (
    // biome-ignore lint/suspicious/noArrayIndexKey: the parts of one fixed text.
    <Fragment key={index}>{index % 2 ? <FileLink target={part}>{part}</FileLink> : part}</Fragment>
  ));
}

import type { ComponentProps } from 'react';
import type { Components } from 'react-markdown';
import { Quote } from './Callout';
import { CodeBlock } from './CodeBlock';
import { placeOf, useMarkdownParts } from './markdownParts';

function Link(props: ComponentProps<'a'>) {
  const { link } = useMarkdownParts();
  const { href, children } = props;
  return (
    (href !== undefined && link?.(href, children)) || (
      <span className="underline" {...placeOf(props)}>
        {children}
      </span>
    )
  );
}

/** A picture the caller has; any other is a link to it, and nothing of it is fetched. */
function Picture(props: ComponentProps<'img'>) {
  const { image } = useMarkdownParts();
  const { src, alt = '' } = props;
  if (typeof src !== 'string' || !src) return alt;
  return image?.(src, alt) || <Link href={src}>{alt || src}</Link>;
}

function Code(props: ComponentProps<'code'>) {
  const { code } = useMarkdownParts();
  const { className, children } = props;
  return (
    <code className={className} {...placeOf(props)}>
      {(typeof children === 'string' && code?.(children)) || children}
    </code>
  );
}

/** How each element of a Markdown text is drawn. */
export const ELEMENTS: Components = {
  a: Link,
  img: Picture,
  code: Code,
  pre: CodeBlock,
  blockquote: Quote,
  // A wide table scrolls sideways on its own, the text around it stays put.
  table: (props) => (
    <div className="overflow-x-auto">
      <table {...placeOf(props)}>{props.children}</table>
    </div>
  ),
  // A task box stands where its item's bullet would be.
  li: (props) => (
    <li
      className={props.className === 'task-list-item' ? '-ml-5 list-none' : undefined}
      {...placeOf(props)}
    >
      {props.children}
    </li>
  ),
  input: ({ checked }) => (
    <input
      type="checkbox"
      disabled
      checked={checked}
      aria-label={checked ? 'Done' : 'Not done'}
      className="mr-2 align-[-2px] accent-primary"
    />
  ),
};

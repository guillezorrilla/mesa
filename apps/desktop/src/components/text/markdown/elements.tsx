import type { ComponentProps, ReactNode } from 'react';
import type { Components } from 'react-markdown';
import { CodeBlock } from './CodeBlock';
import { placeOf, useMarkdownParts } from './markdownParts';
import { Quote } from './Quote';

/** What a caller drew for an element, which says nothing of its place, with that place around it. */
function Placed({ of, children }: { of: object; children: ReactNode }) {
  const place = placeOf(of);
  return place['data-from'] === undefined ? children : <span {...place}>{children}</span>;
}

function Link(props: ComponentProps<'a'>) {
  const { link } = useMarkdownParts();
  const { href, children } = props;
  const drawn = href !== undefined && link?.(href, children);
  return <Placed of={props}>{drawn || <span className="underline">{children}</span>}</Placed>;
}

/** A picture the caller has; any other is a link to it, and nothing of it is fetched. */
function Picture(props: ComponentProps<'img'>) {
  const { image } = useMarkdownParts();
  const { src, alt = '' } = props;
  if (typeof src !== 'string' || !src) return alt;
  const drawn = image?.(src, alt);
  if (drawn) return <Placed of={props}>{drawn}</Placed>;
  return (
    <Link {...placeOf(props)} href={src}>
      {alt || src}
    </Link>
  );
}

function Code(props: ComponentProps<'code'>) {
  const { code, math } = useMarkdownParts();
  const { className, children } = props;
  if (math && className?.includes('math-inline') && typeof children === 'string')
    return math(children, false);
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
  table: function Table(props) {
    const { table } = useMarkdownParts();
    const element = <table {...placeOf(props)}>{props.children}</table>;
    return table ? table(element) : <div className="overflow-x-auto">{element}</div>;
  },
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

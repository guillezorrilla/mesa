import { type ComponentProps, Fragment, useRef } from 'react';
import type { ColouredLine } from './codeColours';
import { useColouredCode } from './useColouredCode';

/**
 * Code in the editor's colours, given once it is on the screen: until then, and for a language nobody
 * knows, it is the same text plain, so nothing moves.
 */
export function ColouredCode({
  code,
  language,
  codeClass,
  ...props
}: { code: string; language?: string; codeClass?: string } & Omit<ComponentProps<'pre'>, 'ref'>) {
  const block = useRef<HTMLPreElement>(null);
  const lines = useColouredCode(block, code, language);
  return (
    <pre ref={block} {...props}>
      <code className={codeClass}>{lines ? <Lines lines={lines} /> : code}</code>
    </pre>
  );
}

const Lines = ({ lines }: { lines: readonly ColouredLine[] }) =>
  lines.map((line, index) => (
    // biome-ignore lint/suspicious/noArrayIndexKey: the lines of one fixed text.
    <Fragment key={index}>
      {index > 0 && '\n'}
      {line.map(({ text, className }, at) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: the pieces of one fixed line.
        <span key={at} className={className}>
          {text}
        </span>
      ))}
    </Fragment>
  ));

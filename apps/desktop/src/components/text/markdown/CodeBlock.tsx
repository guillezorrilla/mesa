import { Copy } from 'lucide-react';
import { type ComponentProps, Fragment, useRef } from 'react';
import { IconButton } from '../../controls/IconButton';
import type { ColouredLine } from './codeColours';
import { type Node, placeOf, textOf, useMarkdownParts } from './markdownParts';
import { useColouredCode } from './useColouredCode';

/**
 * A code block in the editor's colours, given once it is on the screen: until then, and for a
 * language nobody knows, it is the same text plain, so nothing moves.
 */
export function CodeBlock(props: ComponentProps<'pre'> & { node?: unknown }) {
  const node = props.node as Node;
  const code = textOf(node).replace(/\n$/, '');
  const names = node.children?.[0]?.properties?.className;
  const className = Array.isArray(names) ? names.join(' ') : undefined;
  const language = /language-(\S+)/.exec(className ?? '')?.[1];
  const { onCopyCode } = useMarkdownParts();
  const block = useRef<HTMLPreElement>(null);
  const lines = useColouredCode(block, code, language);
  return (
    <div className="group/code relative">
      <pre ref={block} {...placeOf(props)}>
        <code className={className}>{lines ? <Lines lines={lines} /> : code}</code>
      </pre>
      {onCopyCode && (
        <IconButton
          label="Copy code"
          icon={Copy}
          className="absolute top-1 right-1 opacity-0 group-hover/code:opacity-100 focus-visible:opacity-100"
          onClick={() => onCopyCode(code)}
        />
      )}
    </div>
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

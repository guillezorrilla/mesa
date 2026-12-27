import { Copy, WrapText } from 'lucide-react';
import type { ComponentProps } from 'react';
import { IconButton } from '../../controls/IconButton';
import { ColouredCode } from './ColouredCode';
import { type Node, placeOf, textOf, useMarkdownParts } from './markdownParts';

/** A code block in the editor's colours, or what the caller draws for its language (a diagram). */
export function CodeBlock(props: ComponentProps<'pre'> & { node?: unknown }) {
  const node = props.node as Node;
  const code = textOf(node).replace(/\n$/, '');
  const names = node.children?.[0]?.properties?.className;
  const className = Array.isArray(names) ? names.join(' ') : undefined;
  const language = /language-(\S+)/.exec(className ?? '')?.[1];
  const { onCopyCode, block, math, wrap, onWrap } = useMarkdownParts();
  if (math && className?.includes('math-display')) return math(code, true);
  const drawn = language && block?.(code, language);
  return (
    <div className="group/code relative min-w-0">
      {drawn ? (
        <div {...placeOf(props)}>{drawn}</div>
      ) : (
        <ColouredCode
          {...placeOf(props)}
          code={code}
          language={language}
          codeClass={className}
          className={wrap ? 'whitespace-pre-wrap [overflow-wrap:anywhere]' : 'whitespace-pre'}
        />
      )}
      {onWrap && !drawn && (
        <IconButton
          label={wrap ? 'Unwrap lines' : 'Wrap lines'}
          icon={WrapText}
          active={wrap}
          onClick={onWrap}
          className="absolute top-1 right-10 bg-muted opacity-0 group-hover/code:opacity-100 focus-visible:opacity-100"
        />
      )}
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

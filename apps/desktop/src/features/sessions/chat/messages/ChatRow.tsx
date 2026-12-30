import type { ChatItem } from '@mesa/core';
import type { ReactNode } from 'react';
import { READING } from '@/components/text/prose';
import { decoded, isPage, isWeb } from '@/features/files/fileHref';
import { cn } from '@/lib/utils';
import { MessageActions } from '../actions/MessageActions';
import { ChatMarkdown } from '../markdown/ChatMarkdown';
import { ChatImage } from './ChatImage';
import { FileLink } from './FileLink';
import { FoldedPrompt } from './FoldedPrompt';
import { isFileLink, isPath } from './isPath';
import { mesaPrompt } from './mesaPrompt';
import { PathText } from './PathText';
import { StepRun } from './StepRun';
import { WebLink } from './WebLink';

/** The person's message: a plain bubble on the right (a prompt still sending reads the same). */
export const YOU =
  'max-w-[min(85%,48rem)] whitespace-pre-wrap break-words rounded-2xl bg-muted px-4 py-2.5 text-[length:var(--chat-size,15px)] leading-6';

const link = (href: string, children: ReactNode) =>
  isFileLink(href) ? (
    <FileLink target={href}>{children}</FileLink>
  ) : (
    isPage(href) && <WebLink url={href}>{children}</WebLink>
  );
const code = (text: string) => isPath(text) && <FileLink target={text}>{text}</FileLink>;
const image = (src: string, alt: string) =>
  !isWeb(src) && (
    <ChatImage target={decoded(src)} alt={alt}>
      <FileLink target={src}>{alt || src}</FileLink>
    </ChatImage>
  );

/**
 * One row: the person's message as a plain bubble on the right, the agent's as Markdown, a run of
 * steps as its list.
 */
export function ChatRow(props: { message: ChatItem; onCopyCode: (code: string) => void }) {
  const { message } = props;
  if (message.from === 'steps') return <StepRun run={message} />;
  const folded = message.from === 'you' ? mesaPrompt(message.text) : undefined;
  return (
    <MessageActions message={message}>
      {folded ? (
        <FoldedPrompt id={message.id} summary={folded} text={message.text} />
      ) : message.from === 'you' ? (
        <div className={YOU}>
          <PathText text={message.text} />
        </div>
      ) : (
        <div className={cn(READING, 'min-w-0 w-full', 'text-[length:var(--chat-size,15px)]')}>
          <ChatMarkdown
            streaming={message.streaming}
            text={message.text}
            onCopyCode={props.onCopyCode}
            link={link}
            code={code}
            image={image}
          />
        </div>
      )}
    </MessageActions>
  );
}

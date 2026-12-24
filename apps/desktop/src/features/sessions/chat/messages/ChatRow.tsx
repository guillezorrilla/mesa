import type { ChatItem } from '@mesa/core';
import type { ReactNode } from 'react';
import { MarkdownView } from '@/components/text/MarkdownView';
import { decoded, isWeb } from '@/features/files/fileHref';
import { PROSE } from '@/features/vault/NoteMarkdown';
import { cn } from '@/lib/utils';
import { ChatImage } from './ChatImage';
import { FileLink, isPath, PathText, WebLink } from './FileLink';
import { FoldedPrompt } from './FoldedPrompt';
import { MessageTime } from './MessageTime';
import { mesaPrompt } from './mesaPrompt';
import { StepRun } from './StepRun';

/** The person's message: a plain bubble on the right (a prompt still sending reads the same). */
export const YOU =
  'max-w-[min(85%,48rem)] whitespace-pre-wrap break-words rounded-2xl bg-muted px-4 py-2.5 text-[15px] leading-6';
/** The agent's replies: the vault's prose a step larger for reading at length, with tables and code chips. */
const REPLY =
  'w-full text-[15px] text-foreground/85 leading-6 [&_strong]:font-semibold [&_strong]:text-foreground [&_li]:marker:text-muted-foreground [&_:not(pre)>code]:box-decoration-clone [&_:not(pre)>code]:rounded-md [&_:not(pre)>code]:border [&_:not(pre)>code]:bg-muted/60 [&_:not(pre)>code]:px-1.5 [&_:not(pre)>code]:py-0.5 [&_:not(pre)>code]:text-[13px] [&_:not(pre)>code]:text-foreground [&_pre_code]:text-[13px] [&_h1]:mt-6 [&_h2]:mt-6 [&_h3]:mt-5 [&_li]:mt-1 [&_table]:w-full [&_tbody_tr:last-child]:border-0 [&_td]:py-2 [&_td]:pr-6 [&_td]:align-top [&_th]:py-2 [&_th]:pr-6 [&_th]:text-left [&_th]:font-medium [&_th]:whitespace-nowrap [&_tr]:border-b';

const link = (href: string, children: ReactNode) =>
  isPath(href) ? (
    <FileLink target={href}>{children}</FileLink>
  ) : (
    /^https?:/i.test(href) && <WebLink url={href}>{children}</WebLink>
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
 * steps as its list. A message shows its time on hover.
 */
export function ChatRow(props: { message: ChatItem; onCopyCode: (code: string) => void }) {
  const { message } = props;
  if (message.from === 'steps') return <StepRun run={message} />;
  const folded = message.from === 'you' ? mesaPrompt(message.text) : undefined;
  return (
    <li className={cn('group/row relative flex', message.from === 'you' && 'justify-end')}>
      <MessageTime at={message.at} side={message.from === 'you' ? 'right' : 'left'} />
      {folded ? (
        <FoldedPrompt summary={folded} text={message.text} />
      ) : message.from === 'you' ? (
        <div className={YOU}>
          <PathText text={message.text} />
        </div>
      ) : (
        <div className={cn(PROSE, REPLY)}>
          <MarkdownView
            text={message.text}
            onCopyCode={props.onCopyCode}
            link={link}
            code={code}
            image={image}
          />
        </div>
      )}
    </li>
  );
}

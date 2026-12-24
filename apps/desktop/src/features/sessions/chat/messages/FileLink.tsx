import { Globe } from 'lucide-react';
import { Fragment, type ReactNode, use } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { TextLink } from '@/components/controls/TextLink';
import { isHtml } from '@/features/files/isHtml';
import { wayOf } from '@/features/files/useOpenFile';
import { SessionFilesContext } from '../../pane/sessionFiles';

const PATH = String.raw`(?:~?\/|\.{1,2}\/)?(?:[\w.@+[\]-]+\/)*[\w.@+[\]-]*\.[A-Za-z][\w+-]*(?::\d+(?::\d+)?)?`;
const WHOLE = new RegExp(`^${PATH}$`);
const WORD = new RegExp(`(?<=^|\\s)(${PATH})(?=$|[\\s,;])`, 'g');

/** Whether `text` reads as a file, with or without its line. */
export const isPath = (text: string) => WHOLE.test(text);

/** A file named in a chat, opened beside the session; plain text where there is no session. */
export function FileLink(props: { target: string; children: ReactNode }) {
  const files = use(SessionFilesContext);
  if (!files) return props.children;
  const link = (
    <button
      type="button"
      className="rounded-sm text-left underline-offset-2 outline-none hover:underline focus-visible:ring-[3px] focus-visible:ring-ring/50"
      onClick={(event) => void files.follow(props.target, wayOf(event))}
    >
      {props.children}
    </button>
  );
  if (!isHtml(props.target)) return link;
  return (
    <span className="whitespace-nowrap">
      {link}
      <IconButton
        label={`Open preview of ${props.target}`}
        icon={Globe}
        size="icon-xs"
        className="ml-0.5 size-5 align-[-4px]"
        onClick={() => void files.previewNamed(props.target)}
      />
    </span>
  );
}

/** A web address in a chat, opened where the setting says; plain text where there is no session. */
export function WebLink(props: { url: string; children: ReactNode }) {
  const files = use(SessionFilesContext);
  if (!files) return <span className="underline">{props.children}</span>;
  return (
    <TextLink href={props.url} onOpen={() => files.web(props.url)}>
      {props.children}
    </TextLink>
  );
}

/** `text` with each file it names as a link. */
export function PathText(props: { text: string }) {
  return props.text.split(WORD).map((part, index) => (
    // biome-ignore lint/suspicious/noArrayIndexKey: the parts of one fixed text.
    <Fragment key={index}>{index % 2 ? <FileLink target={part}>{part}</FileLink> : part}</Fragment>
  ));
}

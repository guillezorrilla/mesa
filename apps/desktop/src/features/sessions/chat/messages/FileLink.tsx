import { Globe } from 'lucide-react';
import { type ReactNode, use } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { isHtml } from '@/features/files/isHtml';
import { wayOf } from '@/features/files/useOpenFile';
import { SessionFilesContext } from '../../pane/files/sessionFiles';
import { TargetTip } from '../markdown/TargetTip';

/** A file named in a chat, opened beside the session; plain text where there is no session. */
export function FileLink(props: { target: string; children: ReactNode }) {
  const files = use(SessionFilesContext);
  if (!files) return props.children;
  const link = (
    <TargetTip target={props.target}>
      <button
        type="button"
        className="rounded-sm text-left underline-offset-2 outline-none hover:underline focus-visible:ring-[3px] focus-visible:ring-ring/80"
        onClick={(event) => void files.follow(props.target, wayOf(event))}
      >
        {props.children}
      </button>
    </TargetTip>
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

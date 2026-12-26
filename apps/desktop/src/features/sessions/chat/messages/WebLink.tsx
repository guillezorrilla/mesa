import { type ReactNode, use } from 'react';
import { TextLink } from '@/components/controls/TextLink';
import { SessionFilesContext } from '../../pane/files/sessionFiles';
import { TargetTip } from '../markdown/TargetTip';

/** A web address in a chat, opened where the setting says; plain text where there is no session. */
export function WebLink(props: { url: string; children: ReactNode }) {
  const files = use(SessionFilesContext);
  if (!files) return <span className="underline">{props.children}</span>;
  return (
    <TargetTip target={props.url}>
      <TextLink href={props.url} onOpen={() => files.web(props.url)}>
        {props.children}
      </TextLink>
    </TargetTip>
  );
}

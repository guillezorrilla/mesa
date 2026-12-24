import { type ReactNode, useRef, useState } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { HeaderControls } from '../HeaderControls';
import { type Content, useObjectUrl } from '../useObjectUrl';

/** A sound or a film with the player's own controls, or a plain word on one the window cannot play. */
export function MediaViewer(props: {
  name: string;
  kind: 'audio' | 'video';
  media: Content;
  /** Its controls in the header. */
  children: ReactNode;
  /** Opens it in the Mac's own app. */
  launch: ReactNode;
}) {
  const { name, kind, media } = props;
  const player = useRef<HTMLMediaElement>(null);
  const [failed, setFailed] = useState(false);
  useObjectUrl(player, media);
  const shared = {
    ref: player as never,
    controls: true,
    'aria-label': name,
    onError: () => setFailed(true),
  };
  return (
    <>
      <HeaderControls>{props.children}</HeaderControls>
      {failed ? (
        <div className="min-h-0 flex-1">
          <CenteredState
            alert
            message={`${name} cannot be played here: its format is not one this window knows, or the file is damaged.`}
            action={props.launch}
          />
        </div>
      ) : (
        <div className="grid min-h-0 flex-1 place-items-center p-6">
          {kind === 'video' ? (
            <video {...shared} playsInline className="max-h-full max-w-full rounded-md" />
          ) : (
            <audio {...shared} className="w-full max-w-md" />
          )}
        </div>
      )}
    </>
  );
}

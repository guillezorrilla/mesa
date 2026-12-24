import type { Config } from '@mesa/core';
import { DropdownMenuItem } from '@/components/ui/dropdown-menu';
import type { OpenWay } from '@/features/files/useOpenFile';
import { usePlace } from '@/lib/place/usePlace';
import type { useTerminalActions } from '../useTerminalActions';
import type { FoundLink } from './linkProvider';

export type WebLinkPlace = Config['terminal']['webLinks'];

const WEB: Record<WebLinkPlace, string> = {
  mesa: 'Open in the Browser panel',
  default: 'Open in your browser',
};

/** What can be done with a link printed in a terminal; a web one lists the setting's place first. */
export function LinkMenuItems(props: {
  link: FoundLink;
  actions: ReturnType<typeof useTerminalActions>;
  webLinks: WebLinkPlace;
  onFile: (way: OpenWay) => void;
  onWeb: (place: WebLinkPlace) => void;
}) {
  const { link, actions, webLinks } = props;
  const { machine } = usePlace();
  const { file } = link;
  if (!file)
    return (
      <>
        {[webLinks, webLinks === 'mesa' ? ('default' as const) : ('mesa' as const)].map((place) => (
          <DropdownMenuItem key={place} onSelect={() => props.onWeb(place)}>
            {WEB[place]}
          </DropdownMenuItem>
        ))}
        <DropdownMenuItem onSelect={() => void actions.copy(link.target, 'the link')}>
          Copy link
        </DropdownMenuItem>
      </>
    );
  return (
    <>
      <DropdownMenuItem onSelect={() => props.onFile({ in: 'mesa' })}>Open beside</DropdownMenuItem>
      {/* Finder is this Mac's, and a machine's files are not on it. */}
      {!machine && (
        <DropdownMenuItem onSelect={() => void actions.reveal(file)}>
          Reveal in Finder
        </DropdownMenuItem>
      )}
      <DropdownMenuItem onSelect={() => void actions.copyPath(file)}>Copy path</DropdownMenuItem>
    </>
  );
}

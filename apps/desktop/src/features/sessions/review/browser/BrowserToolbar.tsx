import { ArrowLeft, ArrowRight, ExternalLink, RotateCcw, Search } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

/** The session browser's address bar: Back, Forward, the address, Reload, open outside. */
export function BrowserToolbar(props: {
  address: string;
  /** The URL loaded; empty until a page loads. */
  current: string;
  busy: boolean;
  acting: boolean;
  onAddress: (address: string) => void;
  onNavigate: () => void;
  onBack: () => void;
  onForward: () => void;
  onReload: () => void;
  onOpenExternal: () => void;
}) {
  return (
    <form
      className="flex gap-1 border-b p-2"
      onSubmit={(event) => {
        event.preventDefault();
        props.onNavigate();
      }}
    >
      <IconButton disabled={!props.current} icon={ArrowLeft} label="Back" onClick={props.onBack} />
      <IconButton
        disabled={!props.current}
        icon={ArrowRight}
        label="Forward"
        onClick={props.onForward}
      />
      <Input
        aria-label="Browser address"
        value={props.address}
        onChange={(event) => props.onAddress(event.target.value)}
        placeholder="https://example.com"
      />
      <Button type="submit" size="icon-sm" disabled={props.busy} aria-label="Go to address">
        <Search aria-hidden />
      </Button>
      <IconButton
        disabled={!props.current || props.busy}
        icon={RotateCcw}
        label="Reload page"
        onClick={props.onReload}
      />
      <IconButton
        disabled={!props.current || props.acting}
        icon={ExternalLink}
        label="Open in default browser"
        onClick={props.onOpenExternal}
      />
    </form>
  );
}

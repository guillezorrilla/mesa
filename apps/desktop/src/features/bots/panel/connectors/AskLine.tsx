import { Copy } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { useToast } from '@/components/status/Toast';
import { usePlatform } from '@/lib/bridge/MesaRoot';

/** One way to ask: `words` with Copy, between what to do and what follows them. */
export function AskLine(props: { before?: string; words: string; after?: string }) {
  const { before, words, after } = props;
  const { clipboard } = usePlatform();
  const toast = useToast();
  return (
    <li className="flex items-center gap-2 rounded-md bg-muted/60 py-1 pr-1 pl-2.5 text-xs">
      <span className="min-w-0 flex-1">
        {before} <code className="break-words font-medium font-mono">{words}</code>
        {after}
      </span>
      <IconButton
        label={`Copy ${words}`}
        icon={Copy}
        size="icon-xs"
        onClick={() =>
          void clipboard.write(words).then(() => toast(`Copied ${words}`, 'confirmation'))
        }
      />
    </li>
  );
}

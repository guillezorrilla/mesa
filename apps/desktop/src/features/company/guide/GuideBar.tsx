import { X } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';

/** In place of the window's title bar while the guide is open: a drag region, and the way out. */
export function GuideBar({ onClose }: { onClose: () => void }) {
  return (
    <header
      data-tauri-drag-region="deep"
      className="flex h-12 shrink-0 select-none items-center gap-3 border-b bg-sidebar pr-4 pl-20"
    >
      <h1 className="min-w-0 flex-1 truncate font-semibold text-sm">Mesa for your company</h1>
      <IconButton
        icon={X}
        label="Close. Everything is saved"
        data-testid="company-close"
        onClick={onClose}
      />
    </header>
  );
}

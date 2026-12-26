import { useToast } from '@/components/status/Toast';
import { usePlatform } from '../bridge/MesaRoot';

/** Puts a text on the clipboard and says so: `what` was copied, or `failed` could not be. */
export function useCopyText() {
  const { clipboard } = usePlatform();
  const toast = useToast();
  return (text: string, what: string, failed = what) =>
    clipboard.write(text).then(
      () => toast(`Copied ${what}`, 'confirmation'),
      (error: unknown) => toast(`Could not copy ${failed}: ${String(error)}`),
    );
}

import { useToast } from '@/components/status/Toast';
import { usePlatform } from '../bridge/MesaRoot';

/** Saves a text as a new file in Downloads and says so. */
export function useSaveText() {
  const { downloads } = usePlatform();
  const toast = useToast();
  return (name: string, text: string) =>
    downloads.save(name, text).then(
      (saved) => toast(`Saved ${saved} to Downloads`, 'confirmation'),
      (error: unknown) => toast(`Could not save ${name}: ${String(error)}`),
    );
}

import { useProfileKept } from '@/lib/profileKept';

/** A Logs tab choice kept per profile on this machine (CONTEXT.md, Cloud Logs), as useProfileKept. */
export const useLogsKept = <T>(name: string, fallback: T) =>
  useProfileKept<T>('logs', name, fallback);

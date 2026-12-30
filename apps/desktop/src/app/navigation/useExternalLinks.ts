import { useEffect } from 'react';
import { useRun } from '@/lib/calls/useCommand';

/**
 * Opens a clicked web link to another site in the default browser: the app's web view drops a
 * `target="_blank"` link and would navigate away from the app on a plain one. `page` is the document
 * they are clicked in, if there is one.
 */
export function useExternalLinks(page: Document | null = document) {
  const run = useRun();
  useEffect(() => {
    if (!page) return;
    const onClick = (event: MouseEvent) => {
      const link = (event.target as Element | null)?.closest?.('a[href]');
      if (!(link instanceof HTMLAnchorElement) || event.defaultPrevented) return;
      const url = new URL(link.href, location.href);
      if (!/^https?:$/.test(url.protocol) || url.origin === location.origin) return;
      event.preventDefault();
      void run('browser.external', { url: url.href });
    };
    page.addEventListener('click', onClick);
    return () => page.removeEventListener('click', onClick);
  }, [run, page]);
}

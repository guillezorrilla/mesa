const LINKS = 'link[rel="stylesheet"]';

/**
 * Keeps `page` in this page's stylesheets, theme and text size. Resolves how to stop, once they are
 * in; `signal` gives up the wait for them.
 */
export async function mirrorLook(page: Document, signal: AbortSignal): Promise<() => void> {
  const from = document.documentElement;
  const to = page.documentElement;
  const attributes = () => {
    for (const { name } of [...to.attributes])
      if (!from.hasAttribute(name)) to.removeAttribute(name);
    for (const { name, value } of from.attributes) to.setAttribute(name, value);
  };
  const sheets = async () => {
    // A link stays once it is in: a dialog's own style comes and goes, and must not load them again.
    const linked = new Set([...page.querySelectorAll<HTMLLinkElement>(LINKS)].map((l) => l.href));
    const old = page.head.querySelectorAll('style');
    const loaded: Promise<void>[] = [];
    for (const sheet of document.head.querySelectorAll<HTMLElement>(`style, ${LINKS}`)) {
      const copy = sheet.cloneNode(true) as HTMLElement;
      if (sheet instanceof HTMLLinkElement) {
        if (linked.has(sheet.href)) continue;
        // The blank page has no address of its own to read a relative one from.
        copy.setAttribute('href', sheet.href);
        loaded.push(
          new Promise((done, failed) => {
            copy.addEventListener('load', () => done());
            copy.addEventListener('error', () => failed(new Error('its styles did not load')));
            signal.addEventListener('abort', () => failed(signal.reason));
          }),
        );
      }
      page.head.append(copy);
    }
    // The old ones go once the new ones are in, so it is never without.
    await Promise.all(loaded);
    for (const sheet of old) sheet.remove();
  };
  attributes();
  await sheets();
  signal.throwIfAborted();
  const root = new MutationObserver(attributes);
  root.observe(from, { attributes: true });
  const head = new MutationObserver(() => void sheets().catch(() => {}));
  head.observe(document.head, { childList: true, subtree: true, characterData: true });
  return () => {
    root.disconnect();
    head.disconnect();
  };
}

const STYLES = 'style, link[rel="stylesheet"]';

/** Keeps `page` in this page's stylesheets, theme and text size. Resolves how to stop, once they are in. */
export async function mirrorLook(page: Document): Promise<() => void> {
  const from = document.documentElement;
  const to = page.documentElement;
  const attributes = () => {
    for (const { name } of [...to.attributes])
      if (!from.hasAttribute(name)) to.removeAttribute(name);
    for (const { name, value } of from.attributes) to.setAttribute(name, value);
  };
  const sheets = () => {
    const copies = [...document.head.querySelectorAll<HTMLElement>(STYLES)].map((sheet) => {
      const copy = sheet.cloneNode(true) as HTMLElement;
      // The blank page has no address of its own to read a relative one from.
      if (sheet instanceof HTMLLinkElement) copy.setAttribute('href', sheet.href);
      return copy;
    });
    const loaded = copies
      .filter((copy) => copy instanceof HTMLLinkElement)
      .map(
        (link) =>
          new Promise<void>((done, failed) => {
            link.addEventListener('load', () => done());
            link.addEventListener('error', () => failed(new Error('its styles did not load')));
          }),
      );
    const old = page.head.querySelectorAll(STYLES);
    page.head.append(...copies);
    // The old ones go once the new ones are in, so it is never without.
    return Promise.all(loaded).then(() => {
      for (const sheet of old) sheet.remove();
    });
  };
  attributes();
  await sheets();
  const root = new MutationObserver(attributes);
  root.observe(from, { attributes: true });
  const head = new MutationObserver(() => void sheets().catch(() => {}));
  head.observe(document.head, { childList: true, subtree: true, characterData: true });
  return () => {
    root.disconnect();
    head.disconnect();
  };
}

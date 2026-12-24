/** Whether `href` is an address of its own, not a place in this checkout. */
export const isWeb = (href: string) => /^[a-z][a-z\d+.-]*:|^\/\//i.test(href);

/** Whether `href` is a page of the web, which the person may open. */
export const isPage = (href: string) => /^https?:/i.test(href);

/** `href` as the path it stands for. */
export function decoded(href: string) {
  try {
    return decodeURI(href);
  } catch {
    // Written with a percent sign of its own.
    return href;
  }
}

/**
 * The file of the checkout that `href` names in a text at `from`: from its folder, or from the top
 * for one that starts with a slash. None for a web address, a heading of the same text, and a path
 * that leaves the checkout.
 */
export function fileOfHref(href: string, from: string) {
  if (isWeb(href) || !href || href.startsWith('#')) return undefined;
  const path = decoded(href.replace(/[?#].*$/, ''));
  const parts = path.startsWith('/') ? [] : from.split('/').slice(0, -1);
  for (const part of path.split('/')) {
    if (part === '..') {
      if (!parts.length) return undefined;
      parts.pop();
    } else if (part && part !== '.') parts.push(part);
  }
  return parts.join('/') || undefined;
}

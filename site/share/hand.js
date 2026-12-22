// The share link handed to the Mesa app (ADR-0041). A page cannot ask whether an app is installed, so
// the link goes through a frame of its own: a browser with nothing to open it leaves the page as it is.

const OFF = 'mesa-share-stay';

/** Whether this browser opens share links in Mesa by itself. */
export const byItself = () => {
  try {
    return localStorage.getItem(OFF) === null;
  } catch {
    return true;
  }
};

export function setByItself(on) {
  try {
    if (on) localStorage.removeItem(OFF);
    else localStorage.setItem(OFF, '1');
  } catch {
    // A browser that keeps nothing keeps no switch either.
  }
}

/** Mesa is a Mac app; an iPad says it is a Mac, but has a touch screen. */
export const onMac = () => navigator.platform.startsWith('Mac') && navigator.maxTouchPoints === 0;

export function hand(url) {
  const frame = document.createElement('iframe');
  frame.hidden = true;
  frame.src = url;
  document.body.append(frame);
  setTimeout(() => frame.remove(), 60_000);
}

/**
 * Whether this page was gone back to, not opened. A reload counts as opened: Safari says it of a link
 * clicked again while its tab is still there.
 */
export const backAgain = () =>
  performance.getEntriesByType('navigation')[0]?.type === 'back_forward';

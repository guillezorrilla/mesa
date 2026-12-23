// Mesa's site: its addresses, and which answers of the Broker its share page may read.
import type { Env } from './broker.js';

export const SITE = 'https://mesaai.dev';
/** The addresses of the site whose page reads shares: `SITES` in rust/mesa-core's link.rs. */
const VIEWER_ORIGINS = [SITE, 'https://mesa-hq.pages.dev'];

/** Lets the page that asked read `answer`, when it is Mesa's, or the one SHARE_VIEWER_ORIGIN names. */
export function letViewerRead(answer: Response, request: Request, env: Env) {
  const viewers = env.SHARE_VIEWER_ORIGIN ? [env.SHARE_VIEWER_ORIGIN] : VIEWER_ORIGINS;
  const viewer = viewers.find((origin) => origin === request.headers.get('origin'));
  if (viewer) answer.headers.set('access-control-allow-origin', viewer);
  answer.headers.set('vary', 'origin');
}

import { el } from './dom.js';

export function requestView(method, open, report) {
  return el(
    'main',
    { class: 'notice' },
    el('h1', {}, `Shared ${method} request`),
    el(
      'p',
      {},
      'Open this link in Mesa on your Mac to review the template and copy it into API Studio. Opening it does not send the request or start a session.',
    ),
    el('button', { type: 'button', class: 'btn accent', on: { click: open } }, 'Open in Mesa'),
    el('button', { type: 'button', class: 'btn', on: { click: report } }, 'Report this page'),
  );
}

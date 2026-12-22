// Report this page: the share's id and nothing else, through the feedback route (ADR-0025).
import { el } from './dom.js';
import { REPORTS } from './link.js';

/** `text/plain` keeps it a request a page may send without asking first. */
export const report = (id) =>
  fetch(REPORTS, {
    method: 'POST',
    headers: { 'content-type': 'text/plain' },
    credentials: 'omit',
    referrerPolicy: 'no-referrer',
    body: JSON.stringify({
      message: `Reported share: ${id}`,
      version: 'web',
      build: 'web',
      from: 'share page',
    }),
  }).then(
    (answer) => answer.ok,
    () => false,
  );

export function reportDialog(share) {
  const said = el('p', { role: 'status' });
  const send = el('button', { type: 'button', class: 'btn accent' }, 'Send report');
  send.addEventListener('click', async () => {
    send.disabled = true;
    const sent = await report(share.id);
    said.textContent = sent ? 'Reported. Thank you.' : 'The report was not sent. Try again later.';
    send.hidden = sent;
    send.disabled = false;
  });
  const words = share.host
    ? `This share is kept in someone's own bucket at ${share.host}, which Mesa cannot reach. Report it to the bucket's provider, with the id ${share.id}.`
    : `Only the share's id is sent, ${share.id}. Mesa cannot read what is shared, but can take it down.`;
  const close = () => box.close();
  const box = el(
    'dialog',
    { 'aria-labelledby': 'report-title', on: { close: () => box.remove() } },
    el('h2', { id: 'report-title' }, 'Report this page'),
    el('p', {}, words),
    said,
    el(
      'div',
      { class: 'row' },
      el('button', { type: 'button', class: 'btn', on: { click: close } }, 'Close'),
      share.host ? [] : [send],
    ),
  );
  document.body.append(box);
  box.showModal();
}

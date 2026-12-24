// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import { createClient } from '@/lib/client';
import { PlaceContext, THIS_MAC } from '@/lib/place/usePlace';
import { click, fakeBridge, renderWithMesa } from '@/lib/testing';
import { MachinesSettingsPanel } from './MachinesSettingsPanel';

const SILENT = 'Mesa on this Mac did not answer.';

test('a machine whose test or removal got no answer says so', async () => {
  // It answers neither command, as a mesa that was stopped.
  const mac = fakeBridge();
  const place = {
    ...THIS_MAC,
    mac: createClient(mac.bridge),
    known: {
      machines: [{ name: 'tide', alias: 'tide-pool', profile: 'default' }],
      version: '1.0.0',
    },
  };
  await renderWithMesa(
    <PlaceContext value={place}>
      <MachinesSettingsPanel onOpen={() => {}} />
    </PlaceContext>,
    mac.bridge,
  );
  const press = (label: string) =>
    click(document.querySelector(`[aria-label="${label}"]`) ?? undefined);
  await press('Test tide');
  expect(document.body.textContent).toContain(SILENT);
  expect(document.body.textContent).not.toContain('Trying it');
  await press('Remove tide');
  expect(document.body.textContent).toContain(SILENT);
});

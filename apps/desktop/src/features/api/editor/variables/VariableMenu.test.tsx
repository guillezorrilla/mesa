// @vitest-environment happy-dom
import { expect, test, vi } from 'vitest';
import { click, fakeBridge, fill, focusBack, press, renderWithMesa } from '@/lib/testing';
import { UrlField } from '../UrlField';

test('workspace roundtrip inspects a masked token and edits only the last enabled override', async () => {
  const change = vi.fn();
  const jump = vi.fn();
  const row = { key: 'api-host', value: 'default', description: 'base', enabled: true };
  const collection = { id: 'c', name: 'Fleet', variables: [row] };
  const environment = {
    name: 'Stage',
    variables: [row, { ...row, value: 'staging' }, { ...row, enabled: false }],
  };
  const { bridge, calls } = fakeBridge();
  await renderWithMesa(
    <UrlField
      url="{{api-host}}{{path}}"
      variables={[...collection.variables, ...environment.variables]}
      scope={{ collection, environment, change, jump }}
      onChange={() => {}}
    />,
    bridge,
  );
  const pick = (label: string) =>
    click(document.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`) ?? undefined);
  await pick('Inspect api-host');
  const field = document.querySelector<HTMLInputElement>('input[aria-label="Value for api-host"]');
  expect(field?.value).toBe('');
  expect(document.body.innerHTML).not.toContain('staging');
  await pick('Reveal value');
  expect(field?.value).toBe('staging');
  await fill(field, 'preview');
  await press(field, 'Enter');
  expect(change).toHaveBeenCalledWith('environment', [
    row,
    { ...row, value: 'preview' },
    { ...row, enabled: false },
  ]);
  await focusBack();
  await pick('Inspect URL variables');
  await pick('Open collection variables');
  expect(jump).toHaveBeenCalledWith('collection');
  expect(calls).toHaveLength(0);
});

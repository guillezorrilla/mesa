// @vitest-environment happy-dom
import { useState } from 'react';
import { expect, test } from 'vitest';
import { click, fakeBridge, renderWithMesa } from '@/lib/testing';
import { useResetState } from './useResetState';

const shown: string[] = [];
function Draft() {
  const [saved, setSaved] = useState('fog');
  const [draft, setDraft] = useResetState(saved, saved);
  return (
    <>
      <button type="button" data-testid="type" onClick={() => setDraft('tide')} />
      <button type="button" data-testid="save" onClick={() => setSaved('rain')} />
      <Shown text={draft} />
    </>
  );
}
function Shown(props: { text: string }) {
  shown.push(props.text);
  return <p data-testid="draft">{props.text}</p>;
}

test('the state is kept until what it follows changes, and the old one never shows with the new', async () => {
  const byTestId = await renderWithMesa(<Draft />, fakeBridge({}).bridge);
  await click(byTestId('type')[0]);
  expect(byTestId('draft')[0]?.textContent).toBe('tide');
  shown.length = 0;
  await click(byTestId('save')[0]);
  expect(byTestId('draft')[0]?.textContent).toBe('rain');
  expect(new Set(shown)).toEqual(new Set(['rain']));
});

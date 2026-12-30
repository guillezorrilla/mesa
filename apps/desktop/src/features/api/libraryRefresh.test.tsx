// @vitest-environment happy-dom
import type { ApiLibrary } from '@mesa/core/browser';
import { act, useState } from 'react';
import { expect, test } from 'vitest';
import { fakeBridge, renderWithMesa } from '@/lib/testing';
import { type Studio, useStudio } from './useStudio';

test('a refreshed library replaces clean data but preserves a dirty draft and reports the conflict', async () => {
  const library = (revision: number): ApiLibrary => ({
    revision,
    workspaces: [{ id: 'w', name: `Library ${revision}`, collections: [], environments: [] }],
  });
  let studio: Studio | undefined;
  let refresh: (next: ApiLibrary) => void;
  function Screen() {
    const [data, setData] = useState(library(1));
    refresh = setData;
    studio = useStudio(data);
    return null;
  }
  await renderWithMesa(<Screen />, fakeBridge({}).bridge);
  await act(async () => refresh(library(2)));
  expect(studio?.workspace.name).toBe('Library 2');
  await act(async () => studio?.create('collection', 'Draft'));
  await act(async () => refresh(library(3)));
  expect(studio?.collection?.name).toBe('Draft');
  expect(studio?.error).toContain('changed elsewhere');
});

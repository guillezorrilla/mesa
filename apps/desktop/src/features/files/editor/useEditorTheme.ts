import { useEffect } from 'react';
import { useInterfaceDark } from '@/lib/window/useInterfaceDark';
import type { Monaco } from './monaco/loadMonaco';
import { applyTheme } from './monaco/theme';

/** Keeps every editor in the interface's colours, light or dark. */
export function useEditorTheme(monaco: Monaco) {
  const dark = useInterfaceDark();
  useEffect(() => applyTheme(monaco, dark), [monaco, dark]);
}

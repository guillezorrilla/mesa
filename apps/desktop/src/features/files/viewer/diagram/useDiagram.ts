import { useEffect, useState } from 'react';
import { useInterfaceDark } from '@/lib/window/useInterfaceDark';
import { drawDiagram } from './drawDiagram';
import type { Diagram } from './mermaid';

/** Mermaid text drawn in the interface's theme: the last drawing until the next is there. */
export function useDiagram(text: string, wanted = true) {
  const dark = useInterfaceDark();
  const [drawn, setDrawn] = useState<Diagram>();
  useEffect(() => {
    if (wanted) return drawDiagram(text, dark, setDrawn);
  }, [text, dark, wanted]);
  return drawn;
}

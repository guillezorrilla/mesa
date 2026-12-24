import { type ReactNode, useMemo } from 'react';
import { CodeColoursContext } from '@/components/text/markdown/codeColours';
import { useInterfaceDark } from '@/lib/window/useInterfaceDark';
import { colourWith } from './colourCode';

/** Has the code blocks under it coloured as the editor colours a file, in the theme shown. */
export function CodeColours({ children }: { children: ReactNode }) {
  const dark = useInterfaceDark();
  // Kept as it is: each code block colours itself again when it changes.
  const colour = useMemo(() => colourWith(dark), [dark]);
  return <CodeColoursContext value={colour}>{children}</CodeColoursContext>;
}

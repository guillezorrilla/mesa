import { createContext } from 'react';

/** A line of code cut where its colour changes, each piece with the class that colours it. */
export type ColouredLine = readonly { text: string; className?: string }[];
/** Colours code of a language as a fence names it; none for a language nobody knows. */
export type ColourCode = (
  code: string,
  language: string,
) => Promise<readonly ColouredLine[] | undefined>;

/** None where no editor is around to colour with: code stays plain. */
export const CodeColoursContext = createContext<ColourCode | undefined>(undefined);

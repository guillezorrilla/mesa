import type { ReactNode } from 'react';
import { SetBy } from './SetBy';
import { useCompany } from './useSettings';

/** `children`, the control of `path`, or its value and who set it when the company does. */
export function Held(props: {
  id?: string;
  path: string | undefined;
  value: string;
  children: ReactNode;
}) {
  const held = useCompany()?.sets(props.path ?? '');
  return held ? <SetBy id={props.id} value={props.value} /> : props.children;
}

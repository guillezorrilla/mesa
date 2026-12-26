import type { ReactNode } from 'react';
import { useOptional } from '@/lib/calls/useCommand';
import type { FileTarget } from '../tabs/tab';
import { TextImage } from './TextImage';

/** The image at a path of a checkout, inside a text; `children` when it is none, or not there. */
export function FileImage(props: {
  project: string;
  file: FileTarget;
  alt: string;
  onOpen: () => void;
  children: ReactNode;
}) {
  const { checkout, path } = props.file;
  const { data } = useOptional('files.show', { project: props.project, checkout, path });
  if (data?.kind !== 'image' || data.bytes === undefined) return props.children;
  return <TextImage bytes={data.bytes} type={data.type} alt={props.alt} onOpen={props.onOpen} />;
}

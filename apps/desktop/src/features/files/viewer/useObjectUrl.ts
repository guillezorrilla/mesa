import { type RefObject, useEffect } from 'react';
import { fromBase64 } from '@/lib/bridge/bytes';

/** What a file holds: its bytes in base64, or its text. */
export type Content = { type: string } & (
  | { bytes: string; text?: undefined }
  | { text: string; bytes?: undefined }
);

/** Gives `element` the content as its source, under an address of this window alone. */
export function useObjectUrl(
  element: RefObject<{ src: string } | null>,
  { type, bytes, text }: Content,
) {
  useEffect(() => {
    const shown = element.current;
    if (!shown) return;
    const url = URL.createObjectURL(new Blob([text ?? fromBase64(bytes ?? '')], { type }));
    shown.src = url;
    return () => URL.revokeObjectURL(url);
  }, [element, type, bytes, text]);
}

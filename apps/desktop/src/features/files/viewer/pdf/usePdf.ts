import { useEffect, useState } from 'react';
import { type OpenPdf, openPdf, whyNot } from './openPdf';

/** The PDF in `bytes`, once it is open, or why it does not open. */
export function usePdf(bytes: string) {
  const [state, setState] = useState<{ bytes: string; pdf?: OpenPdf; error?: string }>();
  useEffect(() => {
    let shown = true;
    const { opened, close } = openPdf(bytes);
    opened.then(
      (pdf) => shown && setState({ bytes, pdf }),
      (error: unknown) => shown && setState({ bytes, error: whyNot(error) }),
    );
    return () => {
      shown = false;
      close();
    };
  }, [bytes]);
  return state?.bytes === bytes ? state : undefined;
}

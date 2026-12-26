import { fromBase64 } from '@/lib/bridge/bytes';

/**
 * An OSC 52 payload (`c;<base64>`): the text a tmux copy sends out, or null for a query or a
 * payload that does not decode (pane output reaches this parser too).
 */
export const osc52Text = (data: string) => {
  const encoded = data.slice(data.indexOf(';') + 1);
  if (!encoded || encoded === '?') return null;
  try {
    return new TextDecoder().decode(fromBase64(encoded));
  } catch {
    return null;
  }
};

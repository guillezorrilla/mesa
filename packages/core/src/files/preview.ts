import type { Checkout } from '../projects/checkout.js';

/** An HTML file shown beside a session (CONTEXT.md, HTML preview): `mesa files preview`. */
export type FilePreview = {
  checkout: Checkout;
  path: string;
  /** The folder whose files it loads without asking, empty at the checkout's top. */
  folder: string;
  /** Another one once the file's text changed. */
  revision: string;
};

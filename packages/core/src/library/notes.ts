import type { VaultItem } from '../vault/item.js';
import type { VaultPreview } from '../vault/reader.js';
import type { LibraryFileChange } from './library.js';

/** A note of the Company library as `mesa vault read org:<path>` shows it. */
export type CompanyNote = VaultItem & {
  company: string;
  /** Who changed it last; none while an older text of it is used than the newest. */
  changed: { by: string; at: string } | null;
  /** Every other company note with a link to it. */
  backlinks: string[];
} & Extract<VaultPreview, { preview: 'markdown' }>;

/** What would leave this Mac with a proposed note; `id` names exactly these files. */
export type NoteProposalLook = {
  /** Where it goes in the company's vault, after `org:`. */
  path: string;
  company: string;
  /** The company has no note there yet. */
  new: boolean;
  text: string;
  files: LibraryFileChange[];
  id: string;
};

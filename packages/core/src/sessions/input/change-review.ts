export type ChangeReview = {
  profile: string;
  session: string;
  project: string;
  checkout: string;
  path: string;
  staged: boolean;
  baseKind: 'HEAD' | 'index';
  base: string;
  source: string;
  revision: string;
  hunks: { index: number; header: string; text: string }[];
};

export type ChangeReviewInput = {
  profile: string;
  path: string;
  staged: boolean;
  source: string;
  revision: string;
  hunk: number;
  comment: string;
};

export type ChangeReviewPreview = {
  id: string;
  target: string;
  source: string;
  revision: string;
  passage: string;
  comment: string;
  prompt: string;
  path: string;
  baseKind: 'HEAD' | 'index';
  base: string;
  staged: boolean;
};

export type BrowserAnnotationInput = {
  profile: string;
  url: string;
  title: string;
  selector: string;
  text: string;
  comment: string;
  source?: string;
  revision?: string;
};

export type BrowserAnnotationPreview = {
  id: string;
  target: string;
  source: string;
  revision: string;
  passage: string;
  comment: string;
  prompt: string;
  url: string;
  selector: string;
};

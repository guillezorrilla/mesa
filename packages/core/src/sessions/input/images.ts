export type SessionImage = {
  profile: string;
  session: string;
  path: string;
  name: string;
  mime: 'image/png' | 'image/jpeg' | 'image/webp';
  bytes: number;
  revision: string;
  dataUrl: string;
};

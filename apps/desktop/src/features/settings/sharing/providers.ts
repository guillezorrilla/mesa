import type { ShareBucket } from '@mesa/core';

/** The stores a person may name: all but Google's speak S3, so they differ in what to type. */
export const PROVIDERS = {
  aws: { label: 'AWS S3', endpoint: 'https://s3.eu-west-1.amazonaws.com', region: 'eu-west-1' },
  r2: {
    label: 'Cloudflare R2',
    endpoint: 'https://<account>.r2.cloudflarestorage.com',
    region: 'auto',
  },
  b2: {
    label: 'Backblaze B2',
    endpoint: 'https://s3.us-west-004.backblazeb2.com',
    region: 'us-west-004',
  },
  other: {
    label: 'MinIO or other S3',
    endpoint: 'https://storage.example.com',
    region: 'us-east-1',
  },
  gcs: { label: 'Google Cloud Storage', endpoint: '', region: '' },
} as const;

export type Provider = keyof typeof PROVIDERS;

export function providerOf(bucket: ShareBucket | null): Provider {
  if (!bucket) return 'aws';
  if (bucket.kind === 'gcs') return 'gcs';
  if (bucket.endpoint.endsWith('.amazonaws.com')) return 'aws';
  if (bucket.endpoint.endsWith('.r2.cloudflarestorage.com')) return 'r2';
  if (bucket.endpoint.endsWith('.backblazeb2.com')) return 'b2';
  return 'other';
}

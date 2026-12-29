import type {
  ShareAudience,
  ShareBucket,
  ShareBucketName,
  ShareConnected,
  SharedConversation,
  ShareGuide,
  ShareProvider,
  ShareRow,
  ShareStore,
  ShareStoreTest,
} from '@mesa/core';
import { command, commandWith, commandWithStdin, type Recorded } from '../spec';

/** What a person picks before a session is shared. */
export type ShareChoice = {
  expect?: string;
  session: string;
  /** The newest turns alone; all of them without it. */
  last?: number;
  diff: boolean;
  /** Where it goes; the profile's choice without it. */
  store?: 'mesa' | 'own';
  /** Who can open it; the company where this Mac has its key, without it. */
  audience?: ShareAudience;
  days?: number;
};
/** What a person chose for their bucket; the CLI fills in what is left out. */
export type BucketChoice = {
  provider: ShareProvider;
  make: ShareGuide['make'];
  bucket?: string;
  place?: string;
  folder?: string;
  days?: string;
  /** No rule that deletes old files. */
  keepOld?: boolean;
  key?: string;
};
type Shared = Recorded<{ id: string; url: string; expiresAt: string }>;

const choice = ({ session, last, diff, store, audience, days, expect }: ShareChoice) => [
  ...(expect ? [`--expect=${expect}`] : []),
  ...(last ? [`--last=${last}`] : []),
  ...(diff ? [] : ['--no-diff']),
  ...(store ? [`--store=${store}`] : []),
  ...(audience ? [`--audience=${audience}`] : []),
  ...(days ? [`--expires=${days}`] : []),
  '--',
  session,
];

const bucketChoice = ({ provider, make, keepOld, ...options }: BucketChoice) => [
  ...(make === 'have' ? ['--have'] : make === 'new' ? [] : [`--only=${make}`]),
  ...(keepOld ? ['--no-delete'] : []),
  ...(['bucket', 'place', 'folder', 'days', 'key'] as const).flatMap((name) =>
    options[name] === undefined ? [] : [`--${name}=${options[name]}`],
  ),
  '--',
  provider,
];

/** Sharing sessions by link (CONTEXT.md, Share), and the person's own bucket for them. */
export const shareCommands = {
  /** Sends nothing: without a yes it refuses, and the refusal's details are what would leave. */
  'share.preview': commandWith<ShareChoice, never>((args) => ['share', ...choice(args)]),
  'share.create': commandWith<ShareChoice, Shared>((args) => ['share', '--yes', ...choice(args)]),
  /** As `share.preview`, for the session as it is now under its link. */
  'share.updatePreview': commandWith<{ session: string }, never>(({ session }) => [
    'share',
    'update',
    '--',
    session,
  ]),
  'share.update': commandWith<{ session: string; expect?: string }, Shared>(
    ({ session, expect }) => [
      'share',
      'update',
      '--yes',
      ...(expect ? [`--expect=${expect}`] : []),
      '--',
      session,
    ],
  ),
  /** The shared conversation a session here goes on from. */
  'share.show': commandWith<{ session: string }, SharedConversation>(({ session }) => [
    'share',
    'show',
    '--',
    session,
  ]),
  'share.list': command<ShareRow[]>('share', 'list'),
  /** A share's link, which has its key: read by `useCall`, never kept by `useCommand`. */
  'share.link': commandWith<{ share: string }, { url: string }>(({ share }) => [
    'share',
    'link',
    '--',
    share,
  ]),
  'share.remove': commandWith<{ share: string }, Recorded<{ id: string }>>(({ share }) => [
    'share',
    'remove',
    '--',
    share,
  ]),
  'share.store': command<ShareStore>('share', 'store', 'show'),
  'share.store.use': commandWith<{ store: 'mesa' | 'own' }, ShareStore>(({ store }) => [
    'share',
    'store',
    'use',
    '--',
    store,
  ]),
  /** The access key goes on stdin; none keeps the one in the Keychain. */
  'share.store.set': commandWithStdin<
    Omit<ShareBucket, 'prefix'> & { access: string; secret: string },
    ShareStore
  >(
    ({ kind, endpoint, bucket, region }) => [
      'share',
      'store',
      'set',
      `--bucket=${bucket}`,
      ...(kind === 's3' ? [`--endpoint=${endpoint}`, `--region=${region}`] : []),
      '--',
      kind,
    ],
    ({ access, secret }) => (access || secret ? `${access}\n${secret}\n` : ''),
  ),
  'share.store.guide': commandWith<BucketChoice, ShareGuide>((args) => [
    'share',
    'store',
    'guide',
    ...bucketChoice(args),
  ]),
  'share.store.name': commandWith<{ provider: ShareProvider; name: string }, ShareBucketName>(
    ({ provider, name }) => ['share', 'store', 'name', '--', provider, name],
  ),
  /** The paste has the key, so it goes on stdin; an empty one keeps the key there is. */
  'share.store.connect': commandWithStdin<{ choice: BucketChoice; paste: string }, ShareConnected>(
    ({ choice }) => ['share', 'store', 'connect', ...bucketChoice(choice)],
    ({ paste }) => paste,
  ),
  'share.store.test': command<ShareStoreTest>('share', 'store', 'test'),
};

import type {
  ShareBucket,
  SharedConversation,
  ShareRow,
  ShareStore,
  ShareStoreTest,
} from '@mesa/core';
import { command, commandWith, commandWithStdin, type Recorded } from './spec';

/** What a person picks before a session is shared. */
export type ShareChoice = {
  session: string;
  /** The newest turns alone; all of them without it. */
  last?: number;
  diff: boolean;
  /** Where it goes; the profile's choice without it. */
  store?: 'mesa' | 'own';
  days?: number;
};
type Shared = Recorded<{ id: string; url: string; expiresAt: string }>;

const choice = ({ session, last, diff, store, days }: ShareChoice) => [
  ...(last ? [`--last=${last}`] : []),
  ...(diff ? [] : ['--no-diff']),
  ...(store ? [`--store=${store}`] : []),
  ...(days ? [`--expires=${days}`] : []),
  '--',
  session,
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
  'share.update': commandWith<{ session: string }, Shared>(({ session }) => [
    'share',
    'update',
    '--yes',
    '--',
    session,
  ]),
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
  'share.store.test': command<ShareStoreTest>('share', 'store', 'test'),
};

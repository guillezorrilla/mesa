import type { InboxItem } from './inbox-items.js';

export type DeliveryPlan =
  | { kind: 'none' }
  | {
      kind: 'notice' | 'digest';
      id: string;
      ids: string[];
      title: string;
      body: string;
      sound: boolean;
      target: Deliverable['target'] | { kind: 'inbox' };
    };

/** A notice native delivery may send: any but a release notice, which waits in the Inbox. */
type Deliverable = InboxItem & {
  kind: Exclude<InboxItem['kind'], 'release'>;
  target: Exclude<InboxItem['target'], { kind: 'release' }>;
};

import type { ProviderId, ViewQuery } from '@mesa/core';
import type { ComponentProps, ReactNode } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Muted } from '@/components/text/Muted';
import { TrackerIcon } from '../tracker/TrackerIcon';
import { TRACKERS } from '../tracker/trackers';
import { FollowToggles } from './FollowToggles';
import { type CountWords, ViewCount } from './ViewCount';

/**
 * The frame every tracker's Follow dialog shares, which makes a saved view: its icon and title, the
 * tracker's own picker (children), Only mine and Hide done, and the live count of what the view
 * would list, or `waiting` until there is a view to count.
 */
export function FollowDialogFrame(
  props: {
    tracker: ProviderId;
    /** The view picked so far, with its name, when it is complete. */
    view: ViewQuery | undefined;
    name: string;
    /** How the live count words its query. */
    words: CountWords;
    waiting: string;
    disabled: boolean;
    onSubmit: () => void;
    onCancel: () => void;
    children: ReactNode;
  } & ComponentProps<typeof FollowToggles>,
) {
  return (
    <ActionDialog
      testId="follow-view-dialog"
      size="medium"
      title={
        <span className="flex items-center gap-2">
          <TrackerIcon tracker={props.tracker} />
          New {TRACKERS[props.tracker].short} view
        </span>
      }
      description="Saved for Tasks. Manage views says which projects follow it, for their automations and bots."
      submit={{
        label: 'Save view',
        testId: 'confirm-follow-view',
        disabled: props.disabled,
      }}
      onSubmit={props.onSubmit}
      onCancel={props.onCancel}
    >
      {props.children}
      <FollowToggles
        labels={props.labels}
        mine={props.mine}
        hideDone={props.hideDone}
        onMine={props.onMine}
        onHideDone={props.onHideDone}
      />
      {props.view ? (
        <ViewCount
          view={props.view}
          name={props.name}
          nouns={TRACKERS[props.tracker].nouns}
          words={props.words}
        />
      ) : (
        <Muted role="status">{props.waiting}</Muted>
      )}
    </ActionDialog>
  );
}

import type { ProviderId, ViewQuery } from '@mesa/core';
import type { ComponentProps, ReactNode } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Muted } from '@/components/text/Muted';
import { TrackerIcon } from '../tracker/TrackerIcon';
import { TRACKERS } from '../tracker/trackers';
import { FollowToggles } from './FollowToggles';
import { type CountWords, ViewCount } from './ViewCount';

/**
 * The frame every tracker's Follow dialog shares: its icon and title, the tracker's own picker
 * (children), Only mine and Hide done, and the live count of what the view would list, or
 * `waiting` until there is a view to count. With no project it makes a saved view, and says so.
 */
export function FollowDialogFrame(
  props: {
    tracker: ProviderId;
    /** The project that follows the view; none when it is only saved. */
    project: string | undefined;
    title: string;
    description: string;
    /** The view picked so far, with its name, when it is complete. */
    view: ViewQuery | undefined;
    name: string;
    /** How the live count words its items and its query; Jira's when not given. */
    words?: CountWords;
    waiting: string;
    disabled: boolean;
    onSubmit: () => void;
    onCancel: () => void;
    children: ReactNode;
  } & ComponentProps<typeof FollowToggles>,
) {
  const { project } = props;
  return (
    <ActionDialog
      testId="follow-view-dialog"
      size="wide"
      title={
        <span className="flex items-center gap-2">
          <TrackerIcon tracker={props.tracker} />
          {project ? props.title : `New ${TRACKERS[props.tracker].short} view`}
        </span>
      }
      description={
        project ? props.description : 'Saved for Tasks, and for any project that follows it.'
      }
      submit={{
        label: project ? 'Follow' : 'Save view',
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
        <ViewCount view={props.view} name={props.name} words={props.words} />
      ) : (
        <Muted role="status">{props.waiting}</Muted>
      )}
    </ActionDialog>
  );
}

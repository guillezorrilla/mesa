import type { ClickupSavedView, ViewQuery } from '@mesa/core';
import { useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { RetryAlert } from '@/components/status/RetryAlert';
import { useCommand } from '@/lib/calls/useCommand';
import type { FollowDialogProps } from '../../tracker/trackers';
import { FollowDialogFrame } from '../FollowDialogFrame';
import { useFollowView } from '../useFollowView';
import { ClickupLocationTree } from './ClickupLocationTree';
import { ClickupSavedViews } from './ClickupSavedViews';
import { type ClickupLocation, firstLocation } from './clickupLocations';

const MODES = [
  ['location', 'Location'],
  ['saved', 'Saved view'],
] as const;

/**
 * ClickUp's Follow dialog: a Location (a List, or every List in a Folder
 * or Space, from the Space > Folder > List tree) or a saved view, with Only tasks assigned to me,
 * Hide closed tasks, and the live count, subtasks included. The view is named after what it follows.
 */
export function FollowClickupDialog(props: FollowDialogProps) {
  const locations = useCommand('tickets.locations');
  const [mode, setMode] = useState<'location' | 'saved'>('location');
  const [location, setLocation] = useState<ClickupLocation>();
  const [savedView, setSavedView] = useState<ClickupSavedView>();
  // The first List is picked once: a later read of the tree does not move the pick.
  const first = locations.data && firstLocation(locations.data.workspaces);
  if (!location && first) setLocation(first);
  const picked =
    mode === 'location'
      ? location && { at: { [location.kind]: location.id }, ...location }
      : savedView && { at: { view: savedView.id }, ...savedView };
  const query: ViewQuery | undefined = picked && {
    provider: 'clickup',
    workspace: picked.workspace,
    ...picked.at,
  };
  const { view, name, acting, follow, toggles } = useFollowView(
    props.onFollowed,
    query,
    picked?.name ?? 'ClickUp',
  );
  return (
    <FollowDialogFrame
      tracker="clickup"
      view={view}
      name={name}
      words={{ query: 'the request Mesa sends', extra: ', subtasks included' }}
      waiting={
        locations.data ? 'Pick what to follow.' : locations.error ? '' : 'Reading ClickUp...'
      }
      labels={{ mine: 'Only tasks assigned to me', hideDone: 'Hide closed tasks' }}
      {...toggles}
      disabled={acting || !view}
      onSubmit={follow}
      onCancel={props.onCancel}
    >
      <SegmentedControl
        label="What to follow"
        options={MODES}
        value={mode}
        onChange={setMode}
        className="w-fit"
      />
      {mode === 'location' ? (
        locations.data ? (
          <ClickupLocationTree
            workspaces={locations.data.workspaces}
            picked={location}
            onPick={setLocation}
          />
        ) : (
          locations.error && (
            <RetryAlert
              title="ClickUp could not be read"
              message={locations.error.message}
              onRetry={locations.refresh}
            />
          )
        )
      ) : (
        <ClickupSavedViews picked={savedView} onPick={setSavedView} />
      )}
    </FollowDialogFrame>
  );
}

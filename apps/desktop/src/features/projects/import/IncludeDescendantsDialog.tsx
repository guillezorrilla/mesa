import type { BrowseChild } from '@mesa/core';
import { DESCENDANTS_CAP } from '@mesa/core/browser';
import { ActionDialog } from '@/components/layout/ActionDialog';

/** Asks whether ticking `page` ticks the pages under it too. */
export function IncludeDescendantsDialog(props: {
  page: BrowseChild;
  onInclude: () => void;
  onDismiss: () => void;
}) {
  return (
    <ActionDialog
      testId="include-descendants-dialog"
      title={`Include the pages under ${props.page.title}?`}
      description={`Mesa ticks every page below it, children's children too, up to ${DESCENDANTS_CAP}.`}
      cancel="Only this page"
      submit={{ label: 'Include them', testId: 'include-descendants', disabled: false }}
      onSubmit={props.onInclude}
      onCancel={props.onDismiss}
    />
  );
}

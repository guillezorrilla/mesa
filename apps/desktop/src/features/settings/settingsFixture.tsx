import type { ComponentProps } from 'react';
import { renderWithMesa } from '@/lib/testing';
import { SettingsDialog } from './SettingsDialog';

/** The Settings window, open over `bridge`; `props` are what a test says of it. */
export const renderSettings = (
  bridge: Parameters<typeof renderWithMesa>[1],
  props: Partial<ComponentProps<typeof SettingsDialog>> = {},
  platform?: Parameters<typeof renderWithMesa>[2],
) =>
  renderWithMesa(
    <SettingsDialog
      open
      onOpenChange={() => {}}
      doctorBusy={false}
      onRecheck={() => {}}
      onNavigate={() => {}}
      onReplayTour={() => {}}
      onChanged={() => {}}
      {...props}
    />,
    bridge,
    platform,
  );

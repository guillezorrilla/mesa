import { useState } from 'react';
import { useFilesPane } from '@/features/files/browse/useFilesPane';
import { type FileRequest, useQuickOpen } from '@/features/files/quick/useQuickOpen';
import type { FileTarget } from '@/features/files/tabs/tab';
import { useFileTabs } from '@/features/files/tabs/useFileTabs';
import { type OpenWay, useOpenFile } from '@/features/files/useOpenFile';

/**
 * The project page's files: the open ones, the checkout picked, and on any of the page's tabs Quick Open
 * and Search over it. `toFiles` shows the Files tab, once the tab shown may be left.
 */
export function useProjectFiles(props: {
  project: string;
  request?: FileRequest;
  toFiles: (then: () => void) => void;
}) {
  const { project } = props;
  const tabs = useFileTabs({ key: `mesa.files.${project}`, project });
  const [checkout, setCheckout] = useState('');
  const openFile = useOpenFile();
  const open = (target: FileTarget, way: OpenWay = {}) =>
    void openFile(project, target, way, (here) =>
      props.toFiles(() => {
        setCheckout(here.checkout ?? '');
        void tabs.open(here);
      }),
    );
  const quickOpen = useQuickOpen({ has: true, request: props.request, onOpen: open });
  const side = useFilesPane(props.toFiles);
  return { tabs, checkout, setCheckout, open, quickOpen, side };
}

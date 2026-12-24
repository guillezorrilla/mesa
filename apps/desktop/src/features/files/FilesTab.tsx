import { CheckoutPicker } from '@/features/worktrees/CheckoutPicker';
import { FileArea } from './area/FileArea';
import { FileSearch } from './browse/FileSearch';
import { FilesSidePanel } from './browse/FilesSidePanel';
import { FilesEmptyState } from './FilesEmptyState';
import { FileTree } from './tree/FileTree';
import { type FilesTabProps, useFilesTab } from './useFilesTab';

/**
 * A two-pane repository browser over the same checked file commands as the CLI: the tree and the
 * search of the checkout picked, and the project's open files (`tabs`, the project page's own, so
 * they stay as they are while another of its tabs shows).
 */
export function FilesTab(props: FilesTabProps) {
  const { project, tabs } = props;
  const files = useFilesTab(props);
  const { checkout, focusPane, asked, file } = files;
  return (
    <section
      data-testid="files-workspace"
      aria-label="Files"
      className="flex h-[calc(100vh-13rem)] min-h-[30rem] overflow-hidden rounded-lg border bg-card/40"
    >
      <FilesSidePanel
        pane={files.pane}
        onPane={files.setPane}
        trailing={
          <CheckoutPicker
            project={project}
            label="Files checkout"
            compact
            value={checkout}
            onChange={files.setCheckout}
          />
        }
        files={
          <FileTree
            key={checkout}
            project={project}
            checkout={checkout}
            revision={files.written}
            opened={file}
            onOpen={files.open}
            onMoved={files.moved}
            onRestored={() => file && void tabs.reload(file.id)}
            onSearch={files.search}
            inputRef={files.goToInput}
            fontSize={files.treeFontSize}
          />
        }
        search={
          <FileSearch
            key={`${checkout}:${asked?.times}`}
            project={project}
            checkout={checkout || undefined}
            asked={asked}
            inputRef={files.searchInput}
            fontSize={files.treeFontSize}
            onOpen={files.open}
          />
        }
      />
      <FileArea
        tabs={tabs}
        project={project}
        wholeScreen
        onOpenFile={() => focusPane('files')}
        empty={
          <FilesEmptyState onGoTo={() => focusPane('files')} onSearch={() => focusPane('search')} />
        }
      />
    </section>
  );
}

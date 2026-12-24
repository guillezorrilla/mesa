import { FIXED_SHORTCUTS } from '@mesa/core/browser';
import { ReadingBar } from '@/components/status/ReadingBar';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Muted } from '@/components/text/Muted';
import { ContextMenu, ContextMenuTrigger } from '@/components/ui/context-menu';
import { pressed } from '@/lib/keyboard/shortcutKeys';
import { FileRow } from './FileRow';
import { FileRowMenu } from './FileRowMenu';
import { FileTreeBar } from './FileTreeBar';
import { FileTreeDialogs } from './FileTreeDialogs';
import { RenameField } from './RenameField';
import { type FileTreeProps, useTreeCommands } from './useTreeCommands';

/**
 * The checkout's files as a tree with their git status, which follows the disk. A right-click or a
 * key acts on a row, files dropped from Finder are copied in, and typing in the field filters by
 * name.
 */
export function FileTree(props: FileTreeProps) {
  const commands = useTreeCommands(props);
  const { box, tree, acting, menu, renaming } = commands;
  const { inputRef } = props;
  const { rows } = tree;
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: Cmd+F from anywhere in the pane.
    <div
      className="flex min-h-0 flex-1 flex-col"
      onKeyDown={(event) => {
        if (!pressed(event, FIXED_SHORTCUTS.filterFiles)) return;
        event.preventDefault();
        inputRef.current?.select();
      }}
    >
      <FileTreeBar
        tree={tree}
        inputRef={inputRef}
        busy={acting}
        onReveal={commands.onReveal}
        onCreate={() => commands.act('new-file')}
        onGo={() => void commands.go()}
        onSearch={props.onSearch && (() => props.onSearch?.({ query: tree.filter.trim() }))}
      />
      <ContextMenu>
        <ContextMenuTrigger asChild>
          <div
            ref={box}
            {...commands.list}
            role="tree"
            aria-label="File tree"
            className="min-h-0 flex-1 overflow-auto px-1 pb-2"
            style={{ fontSize: props.fontSize }}
            onContextMenu={(event) =>
              menu.openOn(
                (event.target as Element).closest<HTMLElement>('[data-file-row]')?.dataset.fileRow,
              )
            }
          >
            {tree.reading && <ReadingBar label="Reading the files" />}
            {rows.map((row) =>
              row.path === renaming.path ? (
                <RenameField
                  key={row.path}
                  row={row}
                  busy={acting}
                  onRename={(name) => renaming.rename(row, name)}
                  onCancel={() => renaming.cancel(row)}
                />
              ) : (
                <FileRow
                  key={row.path}
                  ref={commands.landing(row)}
                  row={row}
                  selected={props.opened?.path === row.path}
                  tabStop={commands.tabStop === row.path}
                />
              ),
            )}
            {tree.truncated && (
              <Muted size="xs" className="p-2">
                The first 200 files. Type more to narrow them.
              </Muted>
            )}
            {!rows.length && tree.error && (
              <RetryAlert
                title="The files could not be read"
                message={tree.error.message}
                onRetry={() => void tree.refresh()}
              />
            )}
            {!rows.length && !tree.error && !tree.reading && (
              <Muted size="xs" className="p-2">
                {tree.filter ? 'No file fits that.' : 'No files here yet.'}
              </Muted>
            )}
          </div>
        </ContextMenuTrigger>
        <FileRowMenu
          row={menu.row}
          unsaved={menu.unsaved}
          beside={props.beside}
          editor={menu.editor}
          searches={Boolean(props.onSearch)}
          previews={Boolean(props.onPreview)}
          history={menu.history}
          busy={acting}
          onAction={menu.onAction}
          onClosed={menu.onClosed}
        />
      </ContextMenu>
      <FileTreeDialogs
        project={props.project}
        checkout={props.checkout}
        busy={acting}
        dialog={commands.dialog}
      />
    </div>
  );
}

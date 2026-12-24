import { CheckoutPicker } from '@/features/worktrees/CheckoutPicker';
import { FileSearch } from './browse/FileSearch';
import { FilesSidePanel } from './browse/FilesSidePanel';
import { DeleteFileDialog } from './dialogs/DeleteFileDialog';
import { DiscardFileDialog } from './dialogs/DiscardFileDialog';
import { RenameFileDialog } from './dialogs/RenameFileDialog';
import { FileEditor } from './editor/FileEditor';
import { FileEditorSettingsPanel } from './editor/FileEditorSettingsPanel';
import { useEditorPreferences } from './editor/useEditorPreferences';
import { FilesEmptyState } from './FilesEmptyState';
import { FileTabBar } from './FileTabBar';
import { FileTree } from './tree/FileTree';
import { type FilesTabProps, useFilesTab } from './useFilesTab';
import { FileViewer } from './viewer/FileViewer';

/** A two-pane repository browser over the same checked file commands as the CLI. */
export function FilesTab(props: FilesTabProps) {
  const editor = useEditorPreferences();
  const { preferences, treeFontSize } = editor;
  const {
    checkout,
    pane,
    setPane,
    focusPane,
    goToInput,
    searchInput,
    settingsOpen,
    toggleSettings,
    dialog,
    setDialog,
    writes,
    asked,
    search,
    file,
    acting,
    act,
    request,
    discard,
  } = useFilesTab(props);
  const { opened, text, dirty } = file;
  return (
    <section
      data-testid="files-workspace"
      aria-label="Files"
      className="flex h-[calc(100vh-13rem)] min-h-[30rem] overflow-hidden rounded-lg border bg-card/40"
    >
      <FilesSidePanel
        pane={pane}
        onPane={setPane}
        trailing={
          <CheckoutPicker
            project={props.project}
            label="Files checkout"
            compact
            value={checkout}
            onChange={(path) => request({ kind: 'checkout', path })}
          />
        }
        files={
          <FileTree
            key={checkout}
            project={props.project}
            checkout={checkout}
            revision={writes}
            opened={opened ? { path: opened.path, dirty } : undefined}
            onOpen={(target) => request({ kind: 'open', ...target })}
            onMoved={file.moved}
            onRestored={() => void file.reload()}
            onSearch={search}
            inputRef={goToInput}
            fontSize={treeFontSize}
          />
        }
        search={
          <FileSearch
            key={`${checkout}:${asked?.times}`}
            project={props.project}
            checkout={checkout || undefined}
            asked={asked}
            inputRef={searchInput}
            fontSize={treeFontSize}
            onOpen={(target) => request({ kind: 'open', ...target })}
          />
        }
      />
      <div className="flex min-w-0 flex-1 flex-col bg-background/40">
        {opened ? (
          <>
            <FileTabBar
              file={opened}
              dirty={dirty}
              acting={acting}
              canOpenExternally={preferences.external.length > 0}
              settingsOpen={settingsOpen}
              onClose={() => request({ kind: 'close' })}
              onOpenExternally={() => void act(file.openExternally)}
              onReload={() => request({ kind: 'reload' })}
              onRename={() => setDialog('rename')}
              onDelete={() => setDialog('delete')}
              onToggleSettings={toggleSettings}
              onSave={() => void act(file.save)}
              onShowImage={() => request({ kind: 'open', path: opened.path })}
            />
            {settingsOpen && text && (
              <FileEditorSettingsPanel
                preferences={preferences}
                disabled={acting || editor.saving}
                onSave={(key, value) => void editor.save(key, value)}
              />
            )}
            {text ? (
              <div className="flex min-h-0 flex-1 flex-col overflow-auto p-3">
                <FileEditor
                  key={`${opened.path}:${file.openCount}:${preferences.fontSize}:${preferences.tabSize}:${preferences.wordWrap}:${preferences.vim}`}
                  path={opened.path}
                  value={file.draft}
                  initialText={text.text}
                  onChange={file.setDraft}
                  targetLine={text.targetLine}
                  preferences={preferences}
                />
              </div>
            ) : (
              'kind' in opened && (
                <FileViewer
                  key={file.openCount}
                  file={opened}
                  onLoadAnyway={() => void file.load(opened.path, { anySize: true })}
                  onSource={() => request({ kind: 'open', path: opened.path, source: true })}
                />
              )
            )}
          </>
        ) : (
          <FilesEmptyState onGoTo={() => focusPane('files')} onSearch={() => focusPane('search')} />
        )}
      </div>
      {dialog === 'rename' && opened && (
        <RenameFileDialog
          path={opened.path}
          busy={acting}
          onRename={(path) => void act(() => file.rename(path))}
          onCancel={() => setDialog(undefined)}
        />
      )}
      {dialog === 'delete' && opened && (
        <DeleteFileDialog
          path={opened.path}
          busy={acting}
          onDelete={() => void act(file.remove)}
          onCancel={() => setDialog(undefined)}
        />
      )}
      {dialog === 'discard' && (
        <DiscardFileDialog
          path={opened?.path}
          onCancel={discard.cancel}
          onDiscard={discard.confirm}
        />
      )}
    </section>
  );
}

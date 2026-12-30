import { FilePlus2, FolderOpen } from 'lucide-react';
import { useRef } from 'react';
import { TabLine } from '@/components/controls/TabLine';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { usePlace } from '@/lib/place/usePlace';
import { HandoffFields, locationFields } from '../sharing/HandoffFields';
import { type ImportState, limits } from './useImport';

type Selection = ImportState['selection'];

function Picker({ folder, state }: { folder?: boolean; state: Selection }) {
  const input = useRef<HTMLInputElement>(null);
  const disabled = state.pending || !!state.text.trim();
  const open = () => input.current?.click();
  return (
    <>
      <Input
        ref={input}
        type="file"
        multiple
        className="hidden"
        aria-label={folder ? 'Postman dump folder' : 'Definition file'}
        {...(folder ? { webkitdirectory: '' } : { accept: '.json,.yaml,.yml,.curl,.zip' })}
        disabled={disabled}
        onChange={(event) => {
          if (event.target.files) state.choose(event.target.files);
          event.target.value = '';
        }}
      />
      <Button type="button" variant="outline" disabled={disabled} onClick={open}>
        {folder ? <FolderOpen /> : <FilePlus2 />}
        {folder ? 'Choose folder' : 'Choose files'}
      </Button>
    </>
  );
}

export function ImportSourceField(state: Selection) {
  const { machine } = usePlace();
  const {
    files,
    pending,
    choose,
    text,
    mode,
    switchSource,
    clear,
    git,
    setGit,
    target,
    setTarget,
    base,
    setBase,
  } = state;
  if (git)
    return (
      <>
        <HandoffFields location={git} change={setGit} disabled={pending} />
        <Label className="grid gap-2">
          Git revision
          <Input
            value={target}
            disabled={pending}
            placeholder="Working tree"
            onChange={(e) => setTarget(e.target.value)}
          />
        </Label>
        <p className="text-muted-foreground text-xs">
          Enter a branch, tag or commit to restore a saved handoff. Leave blank for local changes.
        </p>
        <Label className="grid gap-2">
          Starting revision (optional)
          <Input
            value={base}
            disabled={pending}
            placeholder="Commit both copies started from"
            onChange={(e) => setBase(e.target.value)}
          />
        </Label>
        <p className="text-muted-foreground text-xs">
          Merge uses it to tell your edits from incoming ones and to point out conflicts.
        </p>
        <Button type="button" variant="ghost" disabled={pending} onClick={() => setGit(undefined)}>
          Use files or pasted text
        </Button>
      </>
    );
  return (
    <>
      <TabLine
        className="flex-wrap border-b pb-1"
        label="Import source"
        look="pill"
        value={mode}
        onChange={switchSource}
        tabs={[
          ['files', 'Files'],
          ['paste', 'Paste text'],
          ['migration', 'Migrate from Postman'],
        ]}
      />
      {mode === 'paste' ? (
        <Textarea
          aria-label="API definition"
          spellCheck={false}
          className="h-52 font-mono text-xs"
          disabled={pending}
          value={text}
          placeholder="Paste a cURL command, Postman JSON or OpenAPI definition"
          onChange={(e) => choose(e.target.value)}
        />
      ) : (
        <>
          {mode === 'migration' && (
            <div className="grid gap-2">
              <h2 className="font-medium">Bring your workspaces over together</h2>
              <ol className="list-decimal space-y-1 pl-5">
                <li>
                  Export collections and environments from Postman. Include globals separately.
                </li>
                <li>
                  Choose a ZIP, folder or files. Include saved workspace listings and authorized
                  responses to check for missing items.
                </li>
                <li>Map folders or files to workspaces. Review matches before adding drafts.</li>
              </ol>
              <p className="text-muted-foreground">
                Check Vault secrets, local files, history and hosted resources separately.
              </p>
            </div>
          )}
          <div className="grid justify-items-center gap-2 rounded-md border border-dashed p-4">
            <div className="flex flex-wrap items-center gap-2">
              <Picker state={state} />
              <Picker state={state} folder />
              {!machine && !files.length && mode === 'files' && (
                <Button
                  type="button"
                  variant="outline"
                  disabled={pending}
                  onClick={() => setGit(locationFields)}
                >
                  From Git revision
                </Button>
              )}
              {files.length > 0 && (
                <Button type="button" variant="ghost" disabled={pending} onClick={clear}>
                  Clear files
                </Button>
              )}
            </div>
            <p className="text-muted-foreground text-xs">
              One ZIP or up to {limits.files} JSON, YAML or .curl files, {limits.perFileMiB} MiB
              each, {limits.totalMiB} MiB total.
            </p>
          </div>
          {files.length > 0 && (
            <FoldGroup
              name={
                String(files.length) + (files.length === 1 ? ' file selected' : ' files selected')
              }
              folded={files.length > 5}
            >
              <p>{files.join(', ')}</p>
            </FoldGroup>
          )}
        </>
      )}
    </>
  );
}

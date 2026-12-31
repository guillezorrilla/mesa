import { formatBytes } from '@mesa/core/browser';
import { FilePlus2, FileText, FolderOpen, X } from 'lucide-react';
import { useRef } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { TabLine } from '@/components/controls/TabLine';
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
  const adding = state.files.length > 0;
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
        {...(folder
          ? { webkitdirectory: '' }
          : { accept: '.json,.yaml,.yml,.raml,.smithy,.xml,.jmx,.curl,.zip' })}
        disabled={disabled}
        onChange={(event) => {
          if (event.target.files) state.choose(event.target.files);
          event.target.value = '';
        }}
      />
      <Button
        type="button"
        size={adding ? 'sm' : 'default'}
        variant={adding ? 'ghost' : 'outline'}
        disabled={disabled}
        onClick={open}
      >
        {folder ? <FolderOpen /> : <FilePlus2 />}
        {folder ? 'Choose folder' : adding ? 'Add files' : 'Choose files'}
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
    remove,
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
  if (files.length) {
    return (
      <section aria-label="Selected files" className="grid min-w-0 gap-1">
        <ul
          className="max-h-48 min-w-0 divide-y overflow-auto rounded-lg border bg-card"
          aria-live="polite"
        >
          {files.map(({ id, name, bytes }) => (
            <li key={id} className="flex items-center gap-3 px-3 py-2">
              <FileText aria-hidden className="size-5 shrink-0 text-muted-foreground" />
              <div className="grid min-w-0 flex-1 gap-0.5">
                <bdi className="font-medium [overflow-wrap:anywhere]">{name}</bdi>
                <span className="text-xs text-muted-foreground">{formatBytes(bytes)}</span>
              </div>
              <IconButton
                label={`Remove ${name}`}
                icon={X}
                className="focus-visible:ring-inset active:bg-accent disabled:opacity-50"
                disabled={pending}
                onClick={() => remove(id)}
              />
            </li>
          ))}
        </ul>
        <div className="flex items-center justify-between">
          {files.length < limits.files && !files.some(({ name }) => /\.zip$/i.test(name)) && (
            <Picker state={state} />
          )}
          {files.length > 1 && (
            <span className="ml-auto text-xs text-muted-foreground">{files.length} files</span>
          )}
        </div>
      </section>
    );
  }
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
          placeholder="Paste a cURL command, an OpenAPI definition or an export from Postman, Insomnia, Hoppscotch, Thunder Client, SoapUI or JMeter"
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
              {!machine && mode === 'files' && (
                <Button
                  type="button"
                  variant="outline"
                  disabled={pending}
                  onClick={() => setGit(locationFields)}
                >
                  From Git revision
                </Button>
              )}
            </div>
            <p className="text-muted-foreground text-xs">
              One ZIP or up to {limits.files} JSON, YAML, RAML, Smithy, XML, JMX or .curl files,{' '}
              {limits.perFileMiB} MiB each, {limits.totalMiB} MiB total.
            </p>
          </div>
        </>
      )}
    </>
  );
}

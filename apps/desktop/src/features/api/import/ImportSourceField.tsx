import { FilePlus2, FolderOpen } from 'lucide-react';
import { useRef } from 'react';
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
        {...(folder ? { webkitdirectory: '' } : { accept: '.json,.yaml,.yml' })}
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
  const { files, pending, choose, text, git, setGit, target, setTarget } = state;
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
        <Button type="button" variant="ghost" disabled={pending} onClick={() => setGit(undefined)}>
          Use files or pasted text
        </Button>
      </>
    );
  return (
    <>
      <div className="flex flex-wrap items-center gap-2">
        <Picker state={state} />
        <Picker state={state} folder />
        {!machine && !files.length && !text && (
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
          <Button type="button" variant="ghost" disabled={pending} onClick={() => choose('')}>
            Clear files
          </Button>
        )}
      </div>
      <p className="text-muted-foreground text-xs">
        JSON or YAML. Up to {limits.files} files, {limits.perFileMiB} MiB each and {limits.totalMiB}{' '}
        MiB total.
      </p>
      {files.length ? (
        <FoldGroup
          name={`${files.length} file${files.length === 1 ? '' : 's'} selected`}
          folded={files.length > 5}
        >
          <p>{files.join(', ')}</p>
        </FoldGroup>
      ) : (
        <Textarea
          aria-label="API definition"
          spellCheck={false}
          className="h-52 font-mono text-xs"
          disabled={pending}
          value={text}
          placeholder="Or paste a JSON or YAML definition"
          onChange={(e) => choose(e.target.value)}
        />
      )}
    </>
  );
}

import type { ApiWorkspace } from '@mesa/core/browser';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import type { ImportState } from './useImport';

type Props = Pick<ImportState, 'preview' | 'destinationFor' | 'assign'> & {
  choices: ApiWorkspace[];
  workspace: ApiWorkspace;
  select: (id: string) => void;
  disabled: boolean;
};

export function ImportDestinations({
  choices,
  workspace,
  select,
  disabled,
  preview,
  destinationFor,
  assign,
}: Props) {
  if (choices.length < 2) return null;
  const files = preview && preview.length > 1 ? preview : [];
  const folders = new Map<string, number[]>();
  files.forEach(({ folder }, i) => {
    if (!folder) return;
    const group = folders.get(folder);
    if (group) group.push(i);
    else folders.set(folder, [i]);
  });
  function picker(label: string, indices: number[], all = false) {
    const first = indices[0];
    const value = all || first === undefined ? workspace.id : destinationFor(first);
    const mixed = indices.some((i) => destinationFor(i) !== value);
    return (
      <NativeSelect
        size="sm"
        aria-label={label}
        disabled={disabled}
        value={mixed ? '' : value}
        onChange={(e) => (all ? select(e.target.value) : assign(indices, e.target.value))}
      >
        {mixed && (
          <NativeSelectOption value="" disabled>
            Custom destinations
          </NativeSelectOption>
        )}
        {choices.map((w, i) => (
          <NativeSelectOption key={w.id} value={w.id}>
            {choices.some((other) => other !== w && other.name === w.name)
              ? `${w.name} (${i + 1})`
              : w.name}
          </NativeSelectOption>
        ))}
      </NativeSelect>
    );
  }
  const row =
    'grid min-w-0 gap-1 sm:grid-cols-[minmax(0,1fr)_minmax(8rem,40%)] sm:items-center sm:gap-3';
  return (
    <div className="grid min-w-0 gap-2">
      <div className={row}>
        <span className="font-medium">
          {files.length ? 'Default workspace' : 'Destination workspace'}
        </span>
        {picker(
          'Destination workspace',
          files.map((_, i) => i),
          true,
        )}
      </div>
      {files.length > 0 && (
        <div className="max-h-56 divide-y overflow-auto rounded-md border px-3 text-xs">
          {Array.from(
            folders,
            ([folder, indices]) =>
              indices.length > 1 && (
                <div key={folder} className={`${row} py-2 font-medium`}>
                  <span>
                    {folder} ({indices.length} files)
                  </span>
                  {picker(`Destination for folder ${folder}`, indices)}
                </div>
              ),
          )}
          <FoldGroup name="Individual file destinations" count={files.length} folded>
            {files.map(({ file, error }, i) => (
              <div key={file} className={`${row} py-2`}>
                <span>{file}</span>
                {error ? (
                  <span className="text-muted-foreground">Cannot import</span>
                ) : (
                  picker(`Destination for ${file}`, [i])
                )}
              </div>
            ))}
          </FoldGroup>
        </div>
      )}
    </div>
  );
}

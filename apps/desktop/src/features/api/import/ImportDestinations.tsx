import type { ApiWorkspace } from '@mesa/core/browser';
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
  const mixed = files.some((_, i) => destinationFor(i) !== workspace.id);
  const options = choices.map((w, i) => (
    <NativeSelectOption key={w.id} value={w.id}>
      {choices.some((other) => other !== w && other.name === w.name)
        ? `${w.name} (${i + 1})`
        : w.name}
    </NativeSelectOption>
  ));
  return (
    <div className="grid gap-2">
      <div className="flex items-center justify-between gap-2">
        <span className="font-medium">
          {files.length ? 'Default workspace' : 'Destination workspace'}
        </span>
        <NativeSelect
          aria-label="Destination workspace"
          disabled={disabled}
          value={mixed ? '' : workspace.id}
          onChange={(e) => select(e.target.value)}
        >
          {mixed && (
            <NativeSelectOption value="" disabled>
              Custom destinations
            </NativeSelectOption>
          )}
          {options}
        </NativeSelect>
      </div>
      {files.length > 0 && (
        <div className="max-h-48 divide-y overflow-auto rounded-md border">
          {files.map(({ file, error }, i) => (
            <div
              key={file}
              className="grid grid-cols-[minmax(0,1fr)_minmax(8rem,40%)] items-center gap-3 px-3 py-2"
            >
              <span className="break-words text-xs">{file}</span>
              {error ? (
                <span className="text-muted-foreground text-xs">Cannot import</span>
              ) : (
                <NativeSelect
                  aria-label={`Destination for ${file}`}
                  value={destinationFor(i)}
                  disabled={disabled}
                  onChange={(e) => assign(i, e.target.value)}
                >
                  {options}
                </NativeSelect>
              )}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

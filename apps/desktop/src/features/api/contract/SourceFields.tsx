import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import type { useContract } from './useContract';

const fields = [
  ['repository', 'Repository folder', '/Users/me/Projects/fleet'],
  ['spec', 'Specification path', 'spec/openapi.yaml'],
  ['native', 'Native Git v3 folder (optional)', 'postman/collections/Fleet'],
  ['base', 'Compare from', 'main'],
  ['target', 'Compare to', 'Working tree'],
] as const;

/** Which specification to read, and the two revisions to compare. */
export function SourceFields({
  source,
  setSource,
  written,
  pending,
  collection,
}: Pick<ReturnType<typeof useContract>, 'source' | 'setSource' | 'written' | 'pending'> & {
  collection?: string;
}) {
  return (
    <fieldset
      className="grid min-w-0 grid-cols-1 gap-4 text-sm [overflow-wrap:anywhere] sm:grid-cols-2"
      disabled={pending}
    >
      {written && (
        <p role="status" className="col-span-full">
          Saved {written}. Review again to see the changes.
        </p>
      )}
      {fields.map(([key, name, hint]) => (
        <div
          key={key}
          className={
            key === 'base' || key === 'target'
              ? 'grid min-w-0 gap-2'
              : 'col-span-full grid min-w-0 gap-2'
          }
        >
          <Label htmlFor={`contract-${key}`}>{name}</Label>
          <Input
            id={`contract-${key}`}
            className="transition-none focus-visible:bg-panel active:bg-panel disabled:bg-panel"
            value={source[key]}
            placeholder={hint}
            onChange={(e) => setSource({ ...source, [key]: e.target.value })}
          />
        </div>
      ))}
      <p className="col-span-full text-muted-foreground">
        Use a branch, tag or commit. Leave the second revision blank to include uncommitted changes.
        {!source.native && collection && <> Compare routes with {collection}.</>}
      </p>
    </fieldset>
  );
}

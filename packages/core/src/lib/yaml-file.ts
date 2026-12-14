import { existsSync, readFileSync, statSync } from 'node:fs';
import type { z } from 'zod';
import { createFileAtomic, writeFileAtomic } from './atomic-file.js';
import { type LockDeps, withFileLock } from './lock-file.js';
import { parseWith } from './schema.js';
import { setYamlText, yamlDocument, yamlText, yamlValue } from './yaml-text.js';

/** Reads and validates a YAML file. The caller checks that it exists. */
export function readYaml<T>(file: string, schema: z.ZodType<T>): T {
  return parseWith(schema, yamlValue(file, readFileSync(file, 'utf8')), file);
}

/**
 * As readYaml, but keys the schema does not know, at any depth, are left out instead of failing,
 * and their dotted paths returned; any other failure still throws. The file is not changed.
 */
export function readKnownYaml<T>(
  file: string,
  schema: z.ZodType<T>,
): { data: T; unknownKeys: string[] } {
  const doc = yamlDocument(file, readFileSync(file, 'utf8'));
  const parsed = schema.safeParse(doc.toJS());
  if (parsed.success) return { data: parsed.data, unknownKeys: [] };
  const unknown = parsed.error.issues.flatMap((issue) =>
    issue.code === 'unrecognized_keys' ? issue.keys.map((key) => [...issue.path, key]) : [],
  );
  for (const path of unknown) doc.deleteIn(path);
  return {
    data: parseWith(schema, doc.toJS(), file),
    unknownKeys: unknown.map((p) => p.join('.')),
  };
}

/**
 * Writes `data` as YAML under an optional header comment. With `exclusive` an existing file is
 * never replaced, and the result is false instead.
 */
export function writeYaml(
  file: string,
  data: unknown,
  opts: { header?: string; mode?: number; exclusive?: boolean } = {},
): boolean {
  const text = yamlText(data, opts.header);
  if (opts.exclusive) return createFileAtomic(file, text, opts.mode);
  writeFileAtomic(file, text, opts.mode);
  return true;
}

/** The value at a dotted path (`worktrees.fetch`) in parsed data; undefined when it has none. */
export const valueAt = (data: unknown, dotted: string): unknown =>
  dotted.split('.').reduce<unknown>((node, k) => (node as Record<string, unknown>)?.[k], data);

/**
 * Sets one dotted path, or removes it when `value` is undefined, keeping comments and the order of
 * the other keys, under `<file>.lock`. The file is rewritten only when the result validates.
 */
export function setYamlPath<T>(
  file: string,
  schema: z.ZodType<T>,
  dotted: string,
  value: unknown,
  lock: LockDeps,
  /** Throws to refuse the validated result, before anything is written. */
  check?: (next: T) => void,
): T {
  return withFileLock(lock, file, () => setPath(file, schema, dotted, value, check));
}

function setPath<T>(
  file: string,
  schema: z.ZodType<T>,
  dotted: string,
  value: unknown,
  check?: (next: T) => void,
): T {
  const changed = setYamlText(file, readFileSync(file, 'utf8'), dotted, value);
  const next = parseWith(schema, changed.value, file);
  check?.(next);
  // The new file keeps the old one's mode: config.yaml holds keys, so it stays 0600.
  writeFileAtomic(file, changed.text, statSync(file).mode & 0o777);
  return next;
}

/**
 * Read-change-write of a YAML state file under `<file>.lock` (changeJson for YAML): `change` gets
 * the current value (undefined when there is no file) and returns the next, written whole and
 * 0600 under the optional header. `change` may throw to change nothing.
 */
export function changeYaml<T>(
  file: string,
  schema: z.ZodType<T>,
  change: (current: T | undefined) => T,
  lock: LockDeps,
  header?: string,
): T {
  return withFileLock(lock, file, () => {
    const next = parseWith(
      schema,
      change(existsSync(file) ? readYaml(file, schema) : undefined),
      file,
    );
    writeYaml(file, next, { header, mode: 0o600 });
    return next;
  });
}

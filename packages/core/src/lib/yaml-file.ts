import { readFileSync } from 'node:fs';
import type { z } from 'zod';
import { parseWith } from './schema.js';
import { yamlDocument } from './yaml-text.js';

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

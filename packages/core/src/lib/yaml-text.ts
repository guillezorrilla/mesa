import { type Document, parseDocument } from 'yaml';
import { MesaError } from './result.js';

/**
 * YAML text as core reads and changes it, before any file, lock or schema (yaml-file.ts adds
 * those): the Rust port rust/crates/yaml is recorded against.
 */

// Position only: the parser's own message quotes source lines, which may hold a key value.
export function yamlDocument(file: string, text: string): Document {
  const doc = parseDocument(text);
  const pos = doc.errors[0]?.linePos?.[0];
  if (doc.errors.length) {
    const at = pos ? ` at line ${pos.line}, column ${pos.col}` : '';
    throw new MesaError('invalid_config', `${file}: not valid YAML${at}`);
  }
  return doc;
}

import { parseProfileLink } from '../links/profile-link.js';

/** The file a `mesa files open` link names (`show` in open_file.rs writes it), or null. */
export function parseFileUri(value: string): {
  project: string;
  path: string;
  checkout?: string;
  line?: number;
  profile?: string;
} | null {
  const link = parseProfileLink(value, 'file', ['checkout', 'line']);
  const [project, path, ...more] = link?.parts ?? [];
  if (!link || !project || !path || more.length) return null;
  const { checkout, line, profile } = link.query;
  if (line !== undefined && !/^[1-9]\d{0,8}$/.test(line)) return null;
  return {
    project,
    path,
    ...(checkout ? { checkout } : {}),
    ...(line ? { line: Number(line) } : {}),
    ...(profile ? { profile } : {}),
  };
}

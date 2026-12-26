import { isSessionId } from '../sessions/record/id.js';
import type { CanvasNode } from '../vault/canvas.js';

/** Interpret Mesa's stable session namespace once for saved-map navigation. */
export function mapSession(node: CanvasNode): {
  project: string;
  id: string;
  label: string;
  summary?: string;
} | null {
  if (!node.id.startsWith('session:') || (node.type !== 'file' && node.type !== 'text'))
    return null;
  const [project, id, extra] = node.id.slice('session:'.length).split(':');
  if (project === undefined || !id || extra !== undefined || !isSessionId(id)) return null;
  try {
    return {
      project: decodeURIComponent(project),
      id,
      label: node.type === 'text' ? node.text.split('\n')[0] || id : id,
      ...(node.type === 'file' ? { summary: node.file } : {}),
    };
  } catch {
    return null;
  }
}

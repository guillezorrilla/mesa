export const methods = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS'];

export function methodColor(method: string): string {
  switch (method) {
    case 'GET':
    case 'HEAD':
      return 'text-state-idle';
    case 'POST':
      return 'text-state-waiting';
    case 'PUT':
      return 'text-state-working';
    case 'DELETE':
      return 'text-state-failed';
    case 'PATCH':
      return 'text-[color:color-mix(in_oklch,var(--state-working)_65%,var(--state-failed))]';
    case 'OPTIONS':
      return 'text-[color:color-mix(in_oklch,var(--state-failed)_55%,var(--state-working))]';
    default:
      return 'text-foreground';
  }
}

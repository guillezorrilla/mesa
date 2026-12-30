import type { ApiCookie } from '@mesa/core/browser';
import { X } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

export function CookieFields({
  cookies,
  change,
}: {
  cookies: ApiCookie[];
  change: (cookies: ApiCookie[]) => void;
}) {
  return (
    <div className="space-y-2">
      <h4 className="font-medium">Cookies for this origin</h4>
      {cookies.map((row, i) => {
        const patch = (part: Partial<ApiCookie>) =>
          change(cookies.map((c) => (c === row ? { ...c, ...part } : c)));
        return (
          // biome-ignore lint/suspicious/noArrayIndexKey: Names and paths are editable.
          <div className="flex items-center gap-2" key={i}>
            <Input
              aria-label="Cookie name"
              placeholder="Name"
              required
              value={row.key}
              onChange={(event) => patch({ key: event.target.value })}
            />
            <Input
              aria-label="Cookie value"
              type="password"
              autoComplete="new-password"
              placeholder="Value"
              value={row.value}
              onChange={(event) => patch({ value: event.target.value })}
            />
            <Input
              aria-label="Cookie path"
              value={row.path}
              onChange={(event) => patch({ path: event.target.value })}
            />
            <IconButton
              label="Remove cookie"
              icon={X}
              onClick={() => change(cookies.filter((c) => c !== row))}
            />
          </div>
        );
      })}
      <Button
        type="button"
        variant="outline"
        size="sm"
        onClick={() => change([...cookies, { key: '', value: '', path: '/', enabled: true }])}
      >
        Add cookie
      </Button>
    </div>
  );
}

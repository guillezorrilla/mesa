import {
  AppWindow,
  BadgeCheck,
  Binary,
  Bird,
  Braces,
  Building2,
  Check,
  ChevronDown,
  Cloud,
  CornerDownRight,
  Fingerprint,
  FlaskConical,
  KeyRound,
  LockOpen,
  type LucideIcon,
  PenLine,
  Shield,
  ShieldCheck,
  TriangleAlert,
  UserRound,
  Waves,
} from 'lucide-react';
import { Fragment, useState } from 'react';
import { MenuRow } from '@/components/controls/MenuRow';
import { Button } from '@/components/ui/button';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { moveAmong } from '@/lib/keyboard/moveAmong';

const icons: Record<string, LucideIcon> = {
  inherit: CornerDownRight,
  key: KeyRound,
  basic: UserRound,
  bearer: BadgeCheck,
  digest: Fingerprint,
  hawk: Bird,
  jwt: Braces,
  oauth1: ShieldCheck,
  oauth2: Shield,
  oauth2Pkce: FlaskConical,
  edgeGrid: Waves,
  asap: Building2,
  awsSigV4: Cloud,
  ntlm: AppWindow,
  encoded: Binary,
  signed: PenLine,
  none: LockOpen,
};
export type AuthChoice = readonly [value: string, label: string];

/** The authorization types in Postman's order: common, one vendor's own, then none. */
export function AuthTypeMenu({
  id,
  value,
  label,
  groups,
  onChange,
}: {
  id: string;
  value: string;
  label: string;
  groups: AuthChoice[][];
  onChange: (value: string) => void;
}) {
  const [open, setOpen] = useState(false);
  const Icon = icons[value] ?? TriangleAlert;
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <Button
          id={id}
          type="button"
          variant="outline"
          size="sm"
          value={value}
          data-auth-type=""
          className="w-full justify-between px-2.5 font-normal"
        >
          <span className="flex min-w-0 items-center gap-2">
            <Icon aria-hidden className="text-muted-foreground" />
            <span className="truncate">{label}</span>
          </span>
          <ChevronDown aria-hidden className="text-muted-foreground" />
        </Button>
      </PopoverTrigger>
      <PopoverContent
        align="start"
        aria-label="Choose authorization"
        className="max-h-(--radix-popover-content-available-height) w-64 overflow-auto rounded-lg p-1.5"
        onKeyDown={(event) => {
          const rows = [...event.currentTarget.querySelectorAll('button')];
          moveAmong(event, rows, event.target as HTMLElement);
        }}
      >
        {groups
          .filter((group) => group.length)
          .map((group, index) => (
            <Fragment key={group[0]?.[0]}>
              {index > 0 && <hr className="my-1.5 border-border" />}
              {group.map(([kind, name]) => {
                const Each = icons[kind] ?? KeyRound;
                return (
                  <MenuRow
                    key={kind}
                    value={kind}
                    aria-current={kind === value || undefined}
                    className="aria-[current=true]:bg-accent"
                    onClick={() => {
                      setOpen(false);
                      if (kind !== value) onChange(kind);
                    }}
                  >
                    <Each aria-hidden className="text-muted-foreground" />
                    {name}
                    {kind === value && <Check aria-hidden className="ml-auto size-3.5" />}
                  </MenuRow>
                );
              })}
            </Fragment>
          ))}
      </PopoverContent>
    </Popover>
  );
}

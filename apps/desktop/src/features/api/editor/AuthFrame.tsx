import { RotateCcw } from 'lucide-react';
import { type ReactNode, useId } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Muted } from '@/components/text/Muted';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { type AuthChoice, AuthTypeMenu } from './AuthTypeMenu';

/** Authorization as two panes: the type and what it does, beside what that type needs. */
export function AuthFrame({
  value,
  title,
  groups,
  onChange,
  place,
  about,
  bare = false,
  children,
}: {
  value: string;
  title: string;
  groups: AuthChoice[][];
  onChange: (value: string) => void;
  /** Where the type can put its authorization, and which of the two it uses. */
  place?: { url: string; on: boolean; change: (url: boolean) => void };
  about?: ReactNode;
  /** The right pane is one message, which has its own title. */
  bare?: boolean;
  children: ReactNode;
}) {
  const id = useId();
  const first = groups.flat().some(([kind]) => kind === 'inherit') ? 'inherit' : 'none';
  return (
    <section
      aria-label="Authorization"
      className="@container/auth flex flex-1 flex-col text-[13px]"
    >
      <div className="grid flex-1 @xl/auth:grid-cols-[16rem_minmax(0,1fr)] gap-5 @xl/auth:gap-0">
        <div className="space-y-4 @xl/auth:pr-5">
          <div className="space-y-2">
            <div className="flex h-6 items-center justify-between">
              <Label htmlFor={id}>Auth type</Label>
              {value !== first && (
                <IconButton
                  icon={RotateCcw}
                  size="icon-xs"
                  label="Reset authorization"
                  onClick={() => onChange(first)}
                />
              )}
            </div>
            <AuthTypeMenu id={id} value={value} label={title} groups={groups} onChange={onChange} />
          </div>
          {about && <Muted size="xs">{about}</Muted>}
          {place && (
            <div className="space-y-2">
              <Label htmlFor={`${id}place`}>Add authorization data to</Label>
              <NativeSelect
                id={`${id}place`}
                size="sm"
                value={place.on ? 'url' : 'header'}
                onChange={(event) => place.change(event.target.value === 'url')}
              >
                <option value="header">Request headers</option>
                <option value="url">{place.url}</option>
              </NativeSelect>
            </div>
          )}
        </div>
        <div className="min-w-0 border-t pt-5 @xl/auth:border-t-0 @xl/auth:border-l @xl/auth:pt-0 @xl/auth:pl-6">
          {bare ? (
            children
          ) : (
            <div className="grid max-w-2xl gap-4 pb-4">
              <h3 className="font-semibold text-lg leading-7">{title}</h3>
              {children}
            </div>
          )}
        </div>
      </div>
    </section>
  );
}

/** One thing the type needs: its name, then its field. */
export function AuthRow({
  title,
  htmlFor,
  children,
}: {
  title: string;
  htmlFor: string;
  children: ReactNode;
}) {
  return (
    <div className="grid grid-cols-[minmax(0,2fr)_minmax(0,3fr)] items-start gap-4">
      <Label htmlFor={htmlFor} className="pt-1.5 font-normal text-[13px] leading-5">
        {title}
      </Label>
      <div className="min-w-0">{children}</div>
    </div>
  );
}

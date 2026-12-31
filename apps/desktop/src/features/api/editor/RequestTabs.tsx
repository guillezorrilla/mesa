import type { ApiAuthorization, ApiRequest } from '@mesa/core/browser';
import { Circle } from 'lucide-react';
import { TabLine } from '@/components/controls/TabLine';
import { queryParams } from './queryParams';
import { isAuth, queryKey } from './send/authorization';

const counted = (name: string, count = 0): [string, string] => [
  name,
  count ? `${name} ${count}` : name,
];

const marked = (name: string, configured: boolean) => (
  <>
    {name}
    {configured && (
      <Circle
        aria-label="Configured"
        className="ml-2 inline-block size-1.5 fill-current text-state-idle"
      />
    )}
  </>
);

/** The parts of a request, with how much each one holds. */
export function RequestTabs({
  request,
  rule,
  value,
  onChange,
}: {
  request: ApiRequest;
  /** What a request that inherits gets from its parent. */
  rule?: ApiAuthorization[string];
  value: string;
  onChange: (tab: string) => void;
}) {
  const mode = request.bodyDraft?.mode;
  const authorized =
    request.auth === 'inherit'
      ? !!rule && rule !== 'none'
      : request.auth !== 'blocked' &&
        !!(request.auth || request.headers.some(isAuth) || queryKey(request));
  return (
    <TabLine
      label="Request"
      look="pill"
      className="shrink-0 overflow-x-auto border-b px-5 py-1 [&_button]:text-[13px]"
      value={value}
      onChange={onChange}
      tabs={[
        ['Docs', 'Docs'],
        counted('Params', queryParams(request).filter((row) => row.enabled).length),
        ['Authorization', marked('Authorization', authorized)],
        counted('Headers', request.headers.filter((row) => row.enabled && row.key).length),
        ['Body', marked('Body', !!request.body || mode === 'binary' || mode === 'form-data')],
        counted('Tests', request.checks?.length),
        ['Settings', 'Settings'],
      ]}
    />
  );
}

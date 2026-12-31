import type { ApiRequest } from '@mesa/core/browser';
import { Circle } from 'lucide-react';
import { TabLine } from '@/components/controls/TabLine';
import { queryParams } from './queryParams';

const counted = (name: string, count = 0): [string, string] => [
  name,
  count ? `${name} ${count}` : name,
];

/** The parts of a request, with how much each one holds. */
export function RequestTabs({
  request,
  value,
  onChange,
}: {
  request: ApiRequest;
  value: string;
  onChange: (tab: string) => void;
}) {
  const mode = request.bodyDraft?.mode;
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
        ['Authorization', 'Authorization'],
        counted('Headers', request.headers.filter((row) => row.enabled && row.key).length),
        [
          'Body',
          <>
            Body
            {(request.body || mode === 'binary' || mode === 'form-data') && (
              <Circle
                aria-label="Configured"
                className="ml-2 inline-block size-1.5 fill-current text-state-idle"
              />
            )}
          </>,
        ],
        counted('Tests', request.checks?.length),
        ['Settings', 'Settings'],
      ]}
    />
  );
}

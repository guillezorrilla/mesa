import type { ShareStoreTest } from '@mesa/core';
import { CircleCheck, CircleX } from 'lucide-react';
import { CopyField } from '@/components/controls/CopyField';

const PASSED: Record<ShareStoreTest['checks'][number]['check'], string> = {
  upload: 'Signed in and uploaded a small file',
  read: 'A signed link reads it',
  cors: "Mesa's page can read it in a browser",
  private: 'Nobody else can list, read or write to the bucket',
  delete: 'Deleted the file again',
  rights: 'The key can do no more than it needs',
};

/** What each check of the bucket found, and the CORS rule to add when a browser cannot read it. */
export function BucketChecks({ tested }: { tested: ShareStoreTest }) {
  return (
    <div role="status" data-testid="bucket-checks" className="grid gap-3 border-t pt-4">
      <ul className="grid gap-2 text-xs">
        {tested.checks.map(({ check, ok, message }) => (
          <li key={check} data-ok={ok} className="flex items-start gap-2">
            {ok ? (
              <CircleCheck aria-hidden className="size-4 shrink-0 text-state-idle" />
            ) : (
              <CircleX aria-hidden className="size-4 shrink-0 text-state-failed" />
            )}
            <span className="break-words">
              <span className="sr-only">{ok ? 'Passed: ' : 'Failed: '}</span>
              {ok ? PASSED[check] : message}
            </span>
          </li>
        ))}
      </ul>
      {tested.checks.some(({ check, ok }) => check === 'cors' && !ok) && (
        <CopyField multiline testId="bucket-cors" value={tested.corsRule} />
      )}
    </div>
  );
}

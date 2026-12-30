import type { ApiContractReview } from '@mesa/core/browser';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { methods } from '../editor/methodColor';
import type { useContract } from './useContract';

export function CheckoutPanel({
  review,
  run,
  native,
}: {
  review: ApiContractReview;
  run: ReturnType<typeof useContract>['run'];
  native: boolean;
}) {
  const [operation, setOperation] = useState('');
  const [method, setMethod] = useState('');
  if (review.target || !review.operations.length) return null;
  const missing = native && review.comparison?.missing.includes(operation);
  return (
    <section className="grid gap-2 border-t pt-3">
      <Label htmlFor="contract-operation">Edit the working tree</Label>
      <NativeSelect
        id="contract-operation"
        value={operation}
        onChange={(event) => {
          setOperation(event.target.value);
          setMethod('');
        }}
      >
        <option value="">Choose an operation</option>
        {review.operations.map((route) => (
          <option key={route} value={route}>
            {route}
          </option>
        ))}
      </NativeSelect>
      {operation && (
        <>
          {missing && (
            <div className="flex flex-wrap items-center gap-2">
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => run('createRequest', operation)}
              >
                Create v3 request
              </Button>
              <code className="text-xs">{review.templates[operation]}</code>
            </div>
          )}
          <Label htmlFor="contract-method">Change method in {review.sources[operation]}</Label>
          <div className="flex flex-wrap items-center gap-2">
            <NativeSelect
              id="contract-method"
              value={method}
              onChange={(event) => setMethod(event.target.value)}
            >
              <option value="">Choose a method</option>
              {[...methods, 'TRACE'].map((name) => (
                <option key={name} value={name} disabled={operation.startsWith(`${name} `)}>
                  {name}
                </option>
              ))}
            </NativeSelect>
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={!method}
              onClick={() => run('changeMethod', operation, method)}
            >
              Save method
            </Button>
            <Button
              type="button"
              variant="ghost"
              size="sm"
              onClick={() => {
                setOperation('');
                setMethod('');
              }}
            >
              Cancel edit
            </Button>
          </div>
          <p className="text-xs text-muted-foreground">
            Saving changes the specification on disk. Review again before generating requests.
          </p>
        </>
      )}
    </section>
  );
}

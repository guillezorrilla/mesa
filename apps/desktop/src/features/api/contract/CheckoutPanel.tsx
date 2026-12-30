import type { ApiContractReview } from '@mesa/core/browser';
import { useRef, useState } from 'react';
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
  const operationField = useRef<HTMLSelectElement>(null);
  const [operation, setOperation] = useState('');
  const [method, setMethod] = useState('');
  if (review.target || !review.operations.length) return null;
  const missing = native && review.comparison?.missing.includes(operation);
  function selectOperation(value: string) {
    setOperation(value);
    setMethod('');
  }

  return (
    <section className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-2 border-t pt-4">
      <Label htmlFor="contract-operation">Edit the working tree</Label>
      <NativeSelect
        ref={operationField}
        id="contract-operation"
        value={operation}
        onChange={(event) => selectOperation(event.target.value)}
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
              <code className="min-w-0 text-xs text-muted-foreground">
                {review.templates[operation]}
              </code>
            </div>
          )}
          <Label htmlFor="contract-method" className="mt-2 flex-wrap leading-snug">
            Change method in <code className="min-w-0 text-xs">{review.sources[operation]}</code>
          </Label>
          <div className="flex flex-wrap items-center gap-2 [&_[data-slot=native-select-wrapper]]:min-w-0 [&_[data-slot=native-select-wrapper]]:flex-[1_1_11rem]">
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
                selectOperation('');
                operationField.current?.focus();
              }}
            >
              Cancel edit
            </Button>
          </div>
          <p className="text-xs text-muted-foreground">
            Save method edits the specification on disk. Review again before generating requests.
          </p>
        </>
      )}
    </section>
  );
}

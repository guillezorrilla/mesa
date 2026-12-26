import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import type { Wrong } from '../../useCompanyGuide';

/** What the company's work emails end in, each in a field of its own. */
export function EmailEndings(props: {
  endings: readonly string[];
  onChange: (endings: string[]) => void;
  wrong: Wrong | undefined;
}) {
  const { endings, onChange } = props;
  const wrong = props.wrong?.field === 'signIn.companies' ? props.wrong.message : undefined;
  return (
    <fieldset className="grid gap-2" aria-describedby="endings-said">
      <legend className="mb-2 font-medium text-sm">Work emails end in</legend>
      {endings.map((ending, index) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: a field is only its place in the list
        <div key={index} className="flex items-center gap-2">
          <Input
            id={`company-ending-${index}`}
            aria-label={`Email ending ${index + 1}`}
            aria-invalid={wrong !== undefined}
            autoComplete="off"
            spellCheck={false}
            placeholder="larkfield.com"
            value={ending}
            onChange={(event) =>
              onChange(endings.map((each, at) => (at === index ? event.target.value : each)))
            }
          />
          {endings.length > 1 && (
            <Button
              type="button"
              variant="ghost"
              aria-label={`Remove ${ending || 'this ending'}`}
              onClick={() => onChange(endings.filter((_, at) => at !== index))}
            >
              Remove
            </Button>
          )}
        </div>
      ))}
      <div>
        <Button
          type="button"
          size="sm"
          variant="outline"
          data-testid="ending-add"
          onClick={() => onChange([...endings, ''])}
        >
          Add another ending
        </Button>
      </div>
      <div id="endings-said">
        {wrong ? (
          <ErrorLine className="text-xs">{wrong}</ErrorLine>
        ) : (
          <Muted size="xs">
            Does your company use more than one? Add them all. An account with any of them can sign
            in.
          </Muted>
        )}
      </div>
    </fieldset>
  );
}

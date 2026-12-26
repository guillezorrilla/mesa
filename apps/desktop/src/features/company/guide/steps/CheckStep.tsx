import type { CompanySetup } from '@mesa/core';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useOptional } from '@/lib/calls/useCommand';
import { PersonPage, personTitle } from '../../welcome/PersonPage';
import { GuideRow } from '../GuideRow';
import { Middle } from '../Middle';
import { Question } from '../Question';
import type { CompanyGuide } from '../useCompanyGuide';

/** What people will read, beside what was left out. */
export function CheckStep({ guide, setup }: { guide: CompanyGuide; setup: CompanySetup }) {
  const { data, error, refresh } = useOptional('company.preview', { team: guide.team });
  const left = setup.steps.filter(({ state }) => state === 'not-now');
  return (
    <Question
      guide={guide}
      wide
      title="This is what your people will read"
      why="They see it once, when they first open Mesa."
      next="It looks right"
      disabled={!data}
      onNext={() => void guide.onward(guide.checked())}
    >
      <div className="grid items-start gap-8 @4xl:grid-cols-[minmax(0,6fr)_minmax(0,4fr)]">
        <article
          data-testid="company-person-page"
          className="grid gap-5 rounded-xl border bg-card p-6 shadow-sm"
        >
          {data ? (
            <>
              <h3 className="font-semibold text-lg">
                {personTitle(data.screen.company, setup.locks)}
              </h3>
              <PersonPage screen={data.screen} />
            </>
          ) : error ? (
            <RetryAlert
              title="The page could not be drawn"
              message={error.message}
              onRetry={() => void refresh()}
            />
          ) : (
            <Middle>Drawing it</Middle>
          )}
        </article>
        <div>
          <h3 className="font-medium text-sm">
            {left.length ? 'You left these out' : 'Nothing is left out'}
          </h3>
          <ul>
            {left.map(({ id, title }) => (
              <GuideRow key={id} title={title}>
                <Button type="button" size="sm" variant="outline" onClick={() => guide.go(id)}>
                  Set up
                </Button>
              </GuideRow>
            ))}
          </ul>
          <Muted className="mt-2">
            {left.length ? 'That is fine. You can add them on any day.' : 'Every part is set up.'}
          </Muted>
        </div>
      </div>
    </Question>
  );
}

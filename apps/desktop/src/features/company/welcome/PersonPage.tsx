import type { CompanyScreen } from '@mesa/core';
import { Muted } from '@/components/text/Muted';
import { CompanyWords } from './CompanyWords';

/** The title of the page a person reads: a Mac the company manages, or an invitation to its skills. */
export const personTitle = (company: string, locks: boolean) =>
  locks ? `${company} manages Mesa on this Mac` : `Join ${company}?`;

/** What a person of the company reads, drawn from the setup. Nothing of it is in force. */
export function PersonPage({ screen, locks }: { screen: CompanyScreen; locks: boolean }) {
  const { needs } = screen;
  return (
    <>
      <CompanyWords
        screen={screen}
        press={locks ? (screen.signIn ? 'Sign in' : 'Continue') : 'Join'}
      />
      {needs.recordKey && (
        <Muted size="xs">They also add the key you give them for the record, once.</Muted>
      )}
      {needs.shareKey && (
        <Muted size="xs">They also add the key you give them for your storage, once.</Muted>
      )}
    </>
  );
}

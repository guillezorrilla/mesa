import type { LibraryHost } from '@mesa/core';
import { GuideField } from '../../GuideField';
import type { useWouldMake } from './useWouldMake';

/** The company's name at `host`, with what a press would make there and as whom under it. */
export function OwnerField(props: {
  host: LibraryHost;
  value: string;
  onValue: (value: string) => void;
  said: ReturnType<typeof useWouldMake>;
}) {
  const { host, said } = props;
  return (
    <GuideField
      field="company"
      label={host === 'GitHub' ? "Your company's name on GitHub" : 'Your workspace on Bitbucket'}
      placeholder="larkfield"
      value={props.value}
      onValue={props.onValue}
      hint={
        said?.would &&
        `Your account ${said.would.account} makes the private repository ${said.would.repository}.`
      }
      wrong={said?.error ? { field: 'company', message: said.error } : undefined}
    />
  );
}

import { NamedSteps } from '@/components/steps/NamedSteps';

/** The bar over each page of the move. */
export const MoveBar = ({ at }: { at: number }) => (
  <NamedSteps steps={['Sign in', 'Choose', 'Check', 'Copy', 'Use it']} current={at} />
);

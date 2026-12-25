import { CodePage } from '../code/CodePage';
import type { PageProps } from '../dialog/MachineDialog';
import { useMachineMove } from './useMachineMove';

/** Connect your code, opened by itself. With a copy that is not in use yet, it goes on to what is left of that. */
export function CodeThenWork(
  props: PageProps & { name: string; also?: string | undefined; onClose: () => void },
) {
  const { name, onView } = props;
  const { move } = useMachineMove(name);
  const goesOn = move && !move.used;
  return (
    <CodePage
      name={name}
      also={props.also}
      next={goesOn ? 'Continue' : 'Done'}
      onNext={goesOn ? () => onView({ view: 'work', name, coded: true }) : props.onClose}
    />
  );
}

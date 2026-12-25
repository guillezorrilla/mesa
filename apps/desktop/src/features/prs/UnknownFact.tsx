import { Muted } from '@/components/text/Muted';

/** In place of a fact the provider did not give, which is not the same as none. */
export function UnknownFact() {
  return (
    <Muted title="The provider did not say" className="text-[13px]">
      Unknown
    </Muted>
  );
}

import { Muted } from '@/components/text/Muted';

/** What a person should know before a machine is made: who can read it, and how big it must be. */
export function GoodToKnow({ disk }: { disk?: string | undefined }) {
  return (
    <>
      <section className="space-y-1">
        <h4 className="font-medium text-sm">Who can read what is on it</h4>
        <Muted>
          Its user, every agent that runs there, and anyone with its disk or a snapshot of it can
          read the sign-ins, keys and notes on the machine. Use a user that only Mesa uses, and an
          encrypted disk. {disk} A cloud's user can often use sudo without a password, and then so
          can every agent there.
        </Muted>
      </section>
      <section className="space-y-1">
        <h4 className="font-medium text-sm">How much memory</h4>
        <Muted>
          We measured 4 GB: two sessions at work and a third agent open used 0.9 GB. With memory
          held to 1 GB, one session did its task with little to spare. 2 GB was not tried. Three
          sessions at work at once and heavy builds, which need more, were not measured.
        </Muted>
      </section>
    </>
  );
}

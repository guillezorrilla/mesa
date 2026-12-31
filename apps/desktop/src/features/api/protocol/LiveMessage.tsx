import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

/** Sends one more message on an open connection, without saving it. */
export function LiveMessage({
  binary,
  pending,
  send,
}: {
  binary: boolean;
  pending: boolean;
  send: (message: string) => Promise<void>;
}) {
  return (
    <form
      className="flex flex-col gap-2 px-5 pb-3 @sm/protocol:flex-row"
      action={async (form) => {
        await send(String(form.get('message')));
      }}
    >
      <Input
        aria-label="Live message"
        name="message"
        placeholder={binary ? 'Send padded base64' : 'Send text without saving it'}
        autoComplete="off"
        spellCheck={false}
        required
      />
      <Button type="submit" disabled={pending}>
        Send message
      </Button>
    </form>
  );
}

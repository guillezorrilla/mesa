import type { ChatAttachment } from '@mesa/core';
import { useRef, useState } from 'react';
import { useToast } from '@/components/status/Toast';
import { useFileDrops } from '@/features/files/tree/useFileDrops';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useCall } from '@/lib/calls/useCommand';
import { usePlace } from '@/lib/place/usePlace';

/**
 * Picks, drops and pastes files for `session`. With `item`, for the comment of the item it names: a
 * file picked there is looked at by the command that sends it, as no session is there to ask.
 */
export function useAttachments(
  session: string,
  profile: string | undefined,
  attach: (files: ChatAttachment[]) => boolean,
  item = false,
) {
  const form = useRef<HTMLFormElement>(null);
  const { pickFile } = usePlatform();
  const call = useCall();
  const toast = useToast();
  const { machine } = usePlace();
  const [pending, setPending] = useState(0);
  const stage = async (file: File | string): Promise<ChatAttachment> => {
    if (typeof file === 'string') {
      if (machine || !profile)
        throw Error(`Attach a file on this Mac${item ? '' : ' in a live chat'}.`);
      const name = file.split('/').at(-1) ?? file;
      if (item || !/\.(png|jpe?g|webp)$/i.test(name)) return { session, profile, path: file, name };
      const result = await call('image.preview', { id: session, path: file });
      if (!result.ok) throw Error(result.error.message);
      const { path, revision } = result.data;
      return { session, profile, name, path, revision };
    }
    if (file.size > 5 * 1024 * 1024) throw Error('Choose a file up to 5 MiB.');
    const data = await new Promise<string>((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result).split(',')[1] ?? '');
      reader.onerror = () => reject(Error('Cannot read the attachment.'));
      reader.readAsDataURL(file);
    });
    const pasted = {
      data,
      name: file.name || 'Clipboard.png',
      image: file.type.startsWith('image/'),
    };
    const result = item
      ? await call('bots.itemAttach', { id: session, ...pasted })
      : await call('chat.attach', { session, ...pasted });
    if (!result.ok) throw Error(result.error.message);
    return result.data;
  };
  const add = async (files: (string | File)[]) => {
    setPending((n) => n + 1);
    const results = await Promise.allSettled(files.map(stage));
    const ready: ChatAttachment[] = [];
    for (const result of results) {
      if (result.status === 'fulfilled') ready.push(result.value);
      else toast(String(result.reason), 'alert');
    }
    const staged = ready.length > 0 && attach(ready);
    setPending((n) => n - 1);
    return staged;
  };
  useFileDrops(form, (_, paths) => {
    if (profile) void add(paths);
  });
  const pick = async () => {
    const file = await pickFile();
    if (file) await add([file]);
  };
  return { form, pick, add, pending: pending > 0 };
}

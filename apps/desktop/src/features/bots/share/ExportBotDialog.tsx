import type { Bot, BotFile } from '@mesa/core';
import { useEffect, useState } from 'react';
import { ActionDialog } from '@/components/ActionDialog';
import { Muted } from '@/components/Muted';
import { said } from '@/components/Toast';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { usePlatform } from '@/lib/MesaRoot';
import { useAct } from '@/lib/useAct';
import { useCall, useRun } from '@/lib/useCommand';
import { useDebouncedValue } from '@/lib/useDebouncedValue';
import { botLabel } from '../botName';
import type { Bots } from '../useBots';
import { BotFileContents } from './BotFileContents';

/** Shows all that a bot's file would say before one is written, in a folder the person picks. */
export function ExportBotDialog({ bots, bot }: { bots: Bots; bot: Bot }) {
  const call = useCall();
  const run = useRun();
  const { pickFolder } = usePlatform();
  const { act, acting } = useAct();
  const [lessons, setLessons] = useState('');
  const given = useDebouncedValue(lessons.trim(), 200);
  const [read, setRead] = useState<{ of: string; contents?: BotFile; refused?: string }>();
  const file = `${bot.name}.bot.json`;
  useEffect(() => {
    let current = true;
    void call('bots.export', { name: bot.name, out: file, lessons: given, check: true }).then(
      (reply) =>
        current &&
        setRead({
          of: given,
          ...(reply.ok ? { contents: reply.data.contents } : { refused: reply.error.message }),
        }),
    );
    return () => {
      current = false;
    };
  }, [call, bot.name, file, given]);
  return (
    <ActionDialog
      testId="export-bot-dialog"
      title={`Export ${botLabel(bot.name)}`}
      description="A file another person can import. Its memory, chats, reports, readings and permission mode stay here."
      size="wide"
      submit={{
        label: 'Choose a folder...',
        testId: 'export-bot',
        disabled: acting || !read?.contents || read.of !== lessons.trim(),
      }}
      onCancel={() => bots.openDialog(undefined)}
      onSubmit={() =>
        void act(async () => {
          const folder = await pickFolder();
          if (!folder) return undefined;
          const out = `${folder}/${file}`;
          const written = await run('bots.export', { name: bot.name, out, lessons: given });
          if (!written) return undefined;
          bots.openDialog(undefined);
          return said(`Wrote ${written.file}`);
        })
      }
    >
      <div className="space-y-2">
        <Label htmlFor="bot-lessons">What it learned that others can use (optional)</Label>
        <Textarea
          id="bot-lessons"
          rows={3}
          placeholder="One fact a line"
          value={lessons}
          onChange={({ target }) => setLessons(target.value)}
        />
      </div>
      {read?.refused && (
        <p role="alert" className="text-destructive text-sm">
          {read.refused}
        </p>
      )}
      {read?.contents ? (
        <BotFileContents file={read.contents} />
      ) : (
        !read && <Muted>Reading the bot...</Muted>
      )}
    </ActionDialog>
  );
}

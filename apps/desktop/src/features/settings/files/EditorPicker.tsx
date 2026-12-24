import { AppWindow, Check } from 'lucide-react';
import { useState } from 'react';
import { CHOICE_CARD } from '@/components/controls/ChoiceCards';
import { useCommand } from '@/lib/calls/useCommand';
import { cn } from '@/lib/utils';
import { TextField } from '../controls/TextField';
import { Held } from '../Held';
import { SettingRow } from '../SettingRow';
import { useSettings } from '../useSettings';

/** An editor's command as JSON: an absolute argv with one {file} argument, which core checks. */
const argv = (text: string) => {
  try {
    const parsed: unknown = JSON.parse(text || '[]');
    if (Array.isArray(parsed) && parsed.every((arg) => typeof arg === 'string'))
      return { value: parsed };
  } catch {}
  return { error: 'Enter a JSON array of argument strings.' };
};

/** The person's own editor: one found on this machine in one click, or any other by its command. */
export function EditorPicker() {
  const { config, acting, save } = useSettings();
  const { editor } = config;
  const found = useCommand('files.editors').data?.editors ?? [];
  const command = JSON.stringify(editor.external);
  const chosen = found.find((each) => JSON.stringify(each.argv) === command);
  const custom = editor.external.length > 0 && !chosen;
  const [typing, setTyping] = useState(false);
  const other = custom || typing;
  const cards = [
    ...found.map((each) => ({
      id: each.id,
      name: each.name,
      on: each === chosen && !typing,
      pick: () => {
        setTyping(false);
        save('editor.external', each.argv);
      },
    })),
    { id: 'other', name: 'Other', on: other, pick: () => setTyping(true) },
  ];
  return (
    <SettingRow
      icon={AppWindow}
      title="My editor"
      description={
        found.length
          ? 'Found on this Mac. Files open at their line.'
          : 'VS Code, Cursor and Zed show here once they are installed. Other takes any command.'
      }
      keywords="external editor command vscode visual studio code cursor zed argv"
      htmlFor={other ? 'editor-external' : undefined}
    >
      <Held path="editor.external" value={chosen?.name ?? (command === '[]' ? 'None' : command)}>
        {/* biome-ignore lint/a11y/useSemanticElements: a fieldset is a form's; this groups toggles. */}
        <div role="group" aria-label="My editor" className="flex flex-wrap gap-2">
          {cards.map((card) => (
            <button
              key={card.id}
              type="button"
              aria-pressed={card.on}
              disabled={acting}
              className={cn(
                CHOICE_CARD,
                'flex min-w-32 flex-1 items-center justify-between gap-2 py-2.5 text-sm outline-none hover:bg-accent focus-visible:ring-[3px] focus-visible:ring-ring/50 disabled:opacity-50',
              )}
              onClick={card.pick}
            >
              {card.name}
              <Check aria-hidden className={cn('size-4', !card.on && 'invisible')} />
            </button>
          ))}
        </div>
        {other && (
          <div className="mt-3 space-y-1.5">
            <TextField
              id="editor-external"
              value={editor.external.length ? command : ''}
              placeholder='["/usr/bin/open","-a","TextEdit","{file}"]'
              className="w-full font-mono text-xs"
              parse={argv}
              // Without an editor, files open in Mesa: both are saved together.
              onSave={(value) =>
                Array.isArray(value) && !value.length
                  ? save('editor', { ...editor, openIn: 'mesa', external: [] })
                  : save('editor.external', value)
              }
            />
            <p className="text-muted-foreground text-xs">
              The program's whole path, then its arguments: {'{file}'} is the file and {'{line}'}{' '}
              its line.
            </p>
          </div>
        )}
      </Held>
    </SettingRow>
  );
}

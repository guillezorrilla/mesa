import type { SkillInventoryRow } from '@mesa/core';
import { ArrowLeft, Eye, Pencil, Save } from 'lucide-react';
import type { ReactNode } from 'react';
import { ListPane } from '@/components/layout/ListPane';
import { MarkdownView } from '@/components/text/MarkdownView';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { FileEditor } from '@/features/files/editor/FileEditor';
import { PROSE } from '@/features/vault/NoteMarkdown';
import { cn } from '@/lib/utils';
import { SkillChips, SkillMark } from './SkillCard';
import { useSkillFile } from './useSkillFile';

/** A Markdown file as it reads: the body, without the frontmatter the header already shows. */
const body = (text: string) => text.replace(/^---\r?\n[\s\S]*?\r?\n---\r?\n/, '');

/**
 * One skill's page: its name, description and chips, its files, and the open file rendered;
 * a writable skill's file opens in the editor and saves only over the revision it read.
 */
export function SkillPanel(props: {
  project: string;
  row: SkillInventoryRow;
  /** The Mesa skill's enable buttons, beside Edit. */
  actions?: ReactNode;
  /** Why the skill is on, off or read-only. */
  notes?: ReactNode;
  onBack: () => void;
  onSaved: () => Promise<void>;
  /** Saves a file into the person's own copy of a read-only skill; whether it was saved. */
  onSaveCopy?: (file: string, text: string) => Promise<boolean>;
  onDirtyChange: (dirty: boolean) => void;
}) {
  const { row, onSaveCopy } = props;
  const skill = useSkillFile(props);
  const { editable, acting, file, opened, draft, dirty, editing } = skill;
  const files = ['SKILL.md', ...row.supportFiles];
  const markdown = /\.md(?:own)?$/i.test(file);
  return (
    <section aria-label="Skill details" className="space-y-4">
      <div className="flex flex-wrap items-center gap-2">
        <Button
          variant="ghost"
          size="sm"
          className="-ml-2 text-muted-foreground"
          disabled={dirty}
          title={dirty ? 'Save or discard your changes first' : undefined}
          onClick={props.onBack}
        >
          <ArrowLeft aria-hidden /> Back to skills
        </Button>
        <span className="ml-auto flex flex-wrap items-center gap-2">
          {props.actions}
          {dirty && (
            <Button size="sm" variant="ghost" onClick={skill.discard}>
              Discard
            </Button>
          )}
          {editable &&
            (editing ? (
              <>
                <Button size="sm" variant="secondary" onClick={() => skill.setEditing(false)}>
                  <Eye aria-hidden /> Preview
                </Button>
                <Button size="sm" disabled={acting || !dirty} onClick={() => void skill.save()}>
                  <Save aria-hidden /> Save
                </Button>
              </>
            ) : (
              <Button
                size="sm"
                variant="secondary"
                disabled={!opened}
                onClick={() => skill.setEditing(true)}
              >
                <Pencil aria-hidden /> {dirty ? 'Edit (unsaved)' : onSaveCopy ? 'Change' : 'Edit'}
              </Button>
            ))}
        </span>
      </div>
      <div className="flex min-h-[30rem] overflow-hidden rounded-lg border bg-card/40">
        {files.length > 1 && (
          <ListPane label="Skill files" className="bg-card p-2">
            <nav aria-label="Skill files" className="space-y-0.5">
              {files.map((name) => (
                <button
                  key={name}
                  type="button"
                  aria-current={name === file || undefined}
                  disabled={dirty}
                  className={cn(
                    'block w-full truncate rounded-md px-2.5 py-1.5 text-left font-mono text-xs text-muted-foreground hover:bg-accent/50 hover:text-foreground disabled:opacity-50',
                    name === file && 'bg-accent text-foreground hover:bg-accent',
                  )}
                  onClick={() => void skill.open(name)}
                >
                  {name}
                </button>
              ))}
            </nav>
          </ListPane>
        )}
        <div className="min-w-0 flex-1 space-y-4 p-6">
          <header className="flex gap-3">
            <SkillMark />
            <div className="min-w-0 space-y-1">
              <h3 className="text-lg font-semibold">{row.name}</h3>
              {row.description && (
                <p className="text-sm text-muted-foreground">{row.description}</p>
              )}
            </div>
          </header>
          <SkillChips row={row} />
          <div className="space-y-1 text-xs text-muted-foreground">
            <p className="break-all font-mono">{row.path}</p>
            {row.readOnlyReason && !onSaveCopy && <p>Read-only: {row.readOnlyReason}.</p>}
            {props.notes}
          </div>
          <div className="border-t pt-5">
            {!opened ? (
              <Muted>Reading {file}...</Muted>
            ) : editing ? (
              <FileEditor
                key={`${row.id}/${file}`}
                path={file}
                value={draft}
                onChange={skill.setDraft}
                previewToggle={false}
              />
            ) : markdown ? (
              <div className={PROSE}>
                <MarkdownView text={file === 'SKILL.md' ? body(draft) : draft} />
              </div>
            ) : (
              <pre className="overflow-auto rounded-md bg-muted p-3 font-mono text-xs">{draft}</pre>
            )}
          </div>
        </div>
      </div>
    </section>
  );
}

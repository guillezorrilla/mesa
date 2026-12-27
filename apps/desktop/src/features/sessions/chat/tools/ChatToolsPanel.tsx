import type { ChatItem, ManagedRow, TreeRow } from '@mesa/core';
import { sessionProjects } from '@mesa/core/browser';
import { ChevronDown, X } from 'lucide-react';
import { use, useState } from 'react';
import { createPortal } from 'react-dom';
import { IconButton } from '@/components/controls/IconButton';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { Textarea } from '@/components/ui/textarea';
import { ActiveSessions } from '@/features/projects/overview/ActiveSessions';
import { RecentSessions } from '@/features/projects/overview/RecentSessions';
import { paneEscape } from '../../pane/paneFocus';
import { PinList } from '../actions/MessageTools';
import { MessageContext } from '../actions/useMessageActions';
import { EditedFiles } from '../messages/EditedFiles';
import { turnEdits } from '../messages/turnEdits';
import { McpPanel } from './McpPanel';
import { MemoryPanel } from './MemoryPanel';
import { destinations, type useChatTools, type WorkspaceTools } from './useChatTools';

export function ChatToolsPanel(props: {
  session: string;
  host: HTMLDivElement;
  workspace: WorkspaceTools;
  row?: TreeRow;
  messages: ChatItem[];
  onSeeAll?: () => void;
}) {
  const actions = use(MessageContext);
  const tools = actions?.tools;
  const project = props.row?.project ?? undefined;
  if (!tools?.open) return null;
  const { active, open } = tools;
  const [label, Icon] = destinations.find(([name]) => name === active) ?? destinations[0];
  return createPortal(
    <section
      key={active}
      aria-label="Chat tools"
      onKeyDown={(event) => paneEscape(event, props.workspace.back)}
      className="space-y-4 p-3 text-sm"
    >
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button size="sm" variant="outline" className="w-full justify-start">
            <Icon />
            {label}
            <ChevronDown className="ml-auto" />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start">
          {destinations.map(([name, Mark]) => (
            <DropdownMenuItem key={name} onSelect={() => open(name)}>
              <Mark className="size-4" />
              {name}
            </DropdownMenuItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
      {active === 'All changes' && (
        <TurnChanges tools={tools} messages={props.messages} onCheckout={props.onSeeAll} />
      )}
      {active === 'Sessions' && project && (
        <ProjectSessions key={project} project={project} workspace={props.workspace} />
      )}
      {active === 'Memory' && <MemoryPanel project={project} back={props.workspace.back} />}
      {active === 'MCP tools' && <McpPanel session={props.session} messages={props.messages} />}
      {active === 'Pins' && <PinList onJump={props.workspace.back} />}
      {active === 'Artifacts' && <Artifacts messages={props.messages} onSeeAll={props.onSeeAll} />}
      {!tools.supported && (active === 'Side chat' || active === 'Summary') && (
        <Muted>
          Separate requests require Claude Code or Codex. This agent cannot restrict tool access for
          them.
        </Muted>
      )}
      {tools.supported && active === 'Summary' && (
        <Summary tools={tools} messages={props.messages} />
      )}
      {tools.supported && active === 'Side chat' && <SideChat tools={tools} />}
    </section>,
    props.host,
  );
}

function ProjectSessions({ project, workspace }: { project: string; workspace: WorkspaceTools }) {
  const [historyOpen, setHistoryOpen] = useState(false);
  const sessions = workspace.rows.filter(
    (row): row is TreeRow & ManagedRow => row.managed && sessionProjects(row).includes(project),
  );
  const props = {
    project,
    sessions,
    onSession: (id: string) => {
      workspace.back();
      workspace.select?.(id);
    },
  };
  return (
    <>
      <h3 className="font-medium">{project}</h3>
      <ActiveSessions {...props}>{null}</ActiveSessions>
      <RecentSessions {...props} state={{ historyOpen, setHistoryOpen }} />
    </>
  );
}
function Artifacts({ messages, onSeeAll }: { messages: ChatItem[]; onSeeAll?: () => void }) {
  const edits = [...turnEdits(messages)].reverse();
  return edits.length ? (
    edits.map(([item, files]) => (
      <EditedFiles key={item.id} files={files} turn={item.turnId ?? item.id} onSeeAll={onSeeAll} />
    ))
  ) : (
    <Muted>No changed files in the loaded turns.</Muted>
  );
}
type Tools = ReturnType<typeof useChatTools>;
function TurnChanges({
  tools,
  messages,
  onCheckout,
}: {
  tools: Tools;
  messages: ChatItem[];
  onCheckout?: () => void;
}) {
  const edits = [...turnEdits(messages)].reverse();
  const selected = tools.changes;
  const entry = selected
    ? edits.find(([item]) => (item.turnId ?? item.id) === selected.turn)
    : edits[0];
  const files = entry?.[1] ?? selected?.files;
  const turn = entry?.[0].turnId ?? entry?.[0].id ?? selected?.turn;
  return (
    <>
      {files && turn ? (
        <>
          <EditedFiles key={turn} files={files} turn={turn} expanded />
          <Muted>
            Changes recorded for this turn.{' '}
            {files.some((file) => !file.preview) &&
              'Files without a preview show only the recorded counts.'}
          </Muted>
        </>
      ) : (
        <Muted>No changes in the loaded turns.</Muted>
      )}
      {onCheckout && (
        <Button variant="outline" size="sm" onClick={onCheckout}>
          Compare current checkout
        </Button>
      )}
    </>
  );
}
function Summary({ tools, messages }: { tools: Tools; messages: ChatItem[] }) {
  const text = messages
    .flatMap((m) => (m.from === 'agent' || m.from === 'you' ? [`${m.from}: ${m.text}`] : []))
    .join('\n\n')
    .slice(-24000);
  return (
    <>
      <Muted>
        Send up to the last 24,000 characters of loaded prompts and replies to this agent in a
        separate request. Tool results and attachments stay out.
      </Muted>
      <Button
        size="sm"
        disabled={tools.pending || !text}
        onClick={() => tools.request('summary', text)}
      >
        {tools.pending ? 'Working...' : tools.summary ? 'Refresh summary' : 'Generate summary'}
      </Button>
      {tools.error?.action === 'summary' && <ErrorLine>{tools.error.message}</ErrorLine>}
      <p className="whitespace-pre-wrap break-words">{tools.summary}</p>
    </>
  );
}
function SideChat({ tools: t }: { tools: Tools }) {
  return (
    <>
      <Muted>
        Ask this agent about a passage. Only this side conversation goes with your question. It
        clears when you leave the chat.
      </Muted>
      {t.history.map((line) => (
        <p key={line.id} className="whitespace-pre-wrap break-words border-b pb-3">
          {line.text}
        </p>
      ))}
      {t.quote && (
        <div className="flex items-start gap-1 rounded-lg bg-muted p-2">
          <p className="line-clamp-4 flex-1 break-words">{t.quote.text}</p>
          <IconButton label="Remove passage" icon={X} onClick={() => t.setQuote(undefined)} />
        </div>
      )}
      <Textarea
        rows={3}
        aria-label="Side question"
        placeholder="Ask a side question..."
        value={t.question}
        onChange={(e) => t.change(e.target.value)}
      />
      {t.error?.action === 'aside' && <ErrorLine>{t.error.message}</ErrorLine>}
      <div className="flex gap-2">
        <Button
          size="sm"
          disabled={t.pending || !t.question.trim()}
          onClick={() => t.request('aside', t.question)}
        >
          {t.pending ? 'Working...' : 'Ask'}
        </Button>
        <Button variant="ghost" size="sm" disabled={t.pending} onClick={t.clear}>
          Clear
        </Button>
      </div>
    </>
  );
}

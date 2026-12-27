import type { ChatItem } from '@mesa/core';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useCommand } from '@/lib/calls/useCommand';

export function McpPanel({ session, messages }: { session: string; messages: ChatItem[] }) {
  const servers = useCommand('chat.mcp', { session });
  const used = new Map<string, string>();
  for (const message of messages) {
    if (message.from !== 'steps') continue;
    for (const step of message.steps) {
      const match = (step.name ?? step.line).match(/mcp__([\w.-]+?)__([\w.-]+)/);
      if (match) used.set(`${match[1]} / ${match[2]}`, step.status);
    }
  }
  return (
    <>
      <div className="flex items-center justify-between">
        <SectionLabel>MCP servers</SectionLabel>
        <Button variant="outline" size="sm" disabled={servers.busy} onClick={servers.refresh}>
          Refresh
        </Button>
      </div>
      {servers.error && <ErrorLine>{servers.error.message}</ErrorLine>}
      {servers.data?.length === 0 && <Muted>No configured servers found.</Muted>}
      {servers.data?.some((s) => s.status) && (
        <Muted>Session status comes from the latest agent startup report.</Muted>
      )}
      {servers.data?.map((s) => (
        <div
          key={`${s.source}:${s.name}`}
          className="flex flex-wrap justify-between gap-1 border-b pb-2"
        >
          <span className="break-all">{s.name}</span>
          <Muted size="xs">
            {s.source} · {s.status ?? (s.disabled ? 'Disabled' : 'Configured')}
          </Muted>
        </div>
      ))}
      <SectionLabel>Last use in this chat</SectionLabel>
      {!used.size && <Muted>No MCP calls in the loaded turns.</Muted>}
      {[...used].map(([name, status]) => (
        <div key={name} className="flex flex-wrap justify-between gap-1">
          <span className="break-all">{name}</span>
          <Muted>{status}</Muted>
        </div>
      ))}
      <Muted>
        Configuration does not confirm a connection. Manage permissions and sign in through your
        agent’s MCP settings.
      </Muted>
    </>
  );
}

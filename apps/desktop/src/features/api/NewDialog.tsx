import type { ApiEnvironment } from '@mesa/core/browser';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { clients, ProtocolField } from './protocol/ProtocolField';
import type { NewKind, Studio } from './useStudio';

export function NewDialog({
  studio: s,
  kind,
  folder,
  copy,
  close,
}: {
  studio: Studio;
  kind: NewKind;
  folder?: string;
  copy?: ApiEnvironment;
  close: () => void;
}) {
  const [name, setName] = useState(copy ? `${copy.name} copy` : '');
  const [protocol, setProtocol] = useState('GraphQL');
  const [path, setPath] = useState(folder ?? '');
  const title = kind === 'request' ? 'New protocol request' : (copy ? 'Duplicate ' : 'New ') + kind;
  const list =
    kind === 'workspace'
      ? s.workspaces
      : kind === 'collection'
        ? s.workspace.collections
        : kind === 'environment'
          ? s.workspace.environments
          : [];
  const exists = list.some((item) => item.name === name.trim());
  return (
    <ActionDialog
      testId="api-new"
      title={title}
      description={
        kind === 'workspace'
          ? 'Group related collections and environments.'
          : `Add to ${kind === 'request' ? ((s.collection ?? s.workspace.collections[0])?.name ?? 'My collection') : s.workspace.name}.`
      }
      onCancel={close}
      submit={{
        testId: 'api-create',
        label: copy ? 'Duplicate' : 'Create',
        disabled: !name.trim() || exists,
      }}
      error={exists ? 'Choose a different name.' : undefined}
      onSubmit={() => {
        s.create(kind, name.trim(), path.trim(), copy?.variables, clients[protocol]);
        close();
      }}
    >
      <div className="grid gap-3">
        <Label className="grid gap-2">
          Name
          <Input
            aria-invalid={exists}
            aria-label="Name"
            value={name}
            onChange={(e) => setName(e.target.value)}
          />
        </Label>
        {kind === 'request' && (
          <>
            <Label className="grid gap-2">
              Request client
              <ProtocolField value={protocol} onChange={setProtocol} />
            </Label>
            <Label className="grid gap-2">
              Folder (optional)
              <Input aria-label="Folder" value={path} onChange={(e) => setPath(e.target.value)} />
            </Label>
          </>
        )}
      </div>
    </ActionDialog>
  );
}

import { KnowledgeContext } from '../KnowledgeContext';
import { VaultOverview } from './VaultOverview';

/** What the vault holds for one project: its hub and notes, and its decisions and vault changes. */
export function ProjectKnowledge(props: {
  project: string;
  onItem: (path: string) => void;
  onImport?: () => void;
}) {
  return (
    <div className="space-y-4">
      <VaultOverview project={props.project} onItem={props.onItem} onImport={props.onImport} />
      <KnowledgeContext project={props.project} />
    </div>
  );
}

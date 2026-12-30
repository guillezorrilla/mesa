import { DraftDetails } from './DraftDetails';

/** What Mesa inferred or could not read while it prepared the requests. */
export function GenerationNotes({ warnings }: { warnings: string[] }) {
  if (!warnings.length) return null;
  if (warnings.length === 1) return <p className="min-w-0 break-words">{warnings[0]}</p>;
  return (
    <DraftDetails summary={`${warnings.length} generation notes`}>
      {warnings.map((warning) => (
        <p key={warning} className="break-words">
          {warning}
        </p>
      ))}
    </DraftDetails>
  );
}

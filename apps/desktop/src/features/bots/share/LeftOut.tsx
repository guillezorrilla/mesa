/** What of a bot's file this Mac has no use for. */
export function LeftOut({ skipped }: { skipped: readonly string[] }) {
  if (skipped.length === 0) return null;
  return (
    <section aria-label="Left out" className="text-sm">
      <p className="font-medium">Left out here</p>
      <ul className="list-disc pl-4 text-muted-foreground">
        {skipped.map((each) => (
          <li key={each}>{each}</li>
        ))}
      </ul>
    </section>
  );
}

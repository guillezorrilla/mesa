/** A profile's name set apart from the words around it, as any word can be one. */
export function ProfileName({ name }: { name: string }) {
  return (
    <span className="rounded border bg-accent px-1.5 py-px font-medium text-[0.9em] text-foreground">
      {name}
    </span>
  );
}

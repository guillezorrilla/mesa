/** A profile's name set apart from the words around it, as any word can be one. */
export function ProfileName({ name }: { name: string }) {
  return (
    <span
      title={name}
      className="inline-block max-w-48 truncate rounded bg-accent px-1 align-bottom font-medium text-foreground"
    >
      {name}
    </span>
  );
}

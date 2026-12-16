/** Someone by their name with the id beside it, or by the id alone. */
export function PersonName({ name, id }: { name?: string; id?: string }) {
  return (
    <>
      {name ?? id}
      {name && id && <span className="ml-1.5 text-muted-foreground">{id}</span>}
    </>
  );
}

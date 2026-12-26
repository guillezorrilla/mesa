/** A file's front matter as a table, folded until it is asked for. */
export function FrontMatter({ rows }: { rows: readonly { key: string; value: string }[] }) {
  return (
    <details data-testid="front-matter" className="rounded-md border px-3 py-1.5 text-xs">
      <summary className="rounded-sm text-muted-foreground">Properties</summary>
      <table className="my-1.5 w-full">
        <tbody>
          {rows.map(({ key, value }) => (
            <tr key={key}>
              <th
                scope="row"
                className="w-1/3 text-left align-top font-normal text-muted-foreground"
              >
                {key}
              </th>
              <td className="break-words font-mono">{value}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </details>
  );
}

/** A diff's added and removed lines, in a diff's colours. */
export function LineCounts(props: { added: number | null; removed: number | null }) {
  return (
    <span className="whitespace-nowrap tabular-nums">
      <span className="text-state-idle">+{props.added ?? 0}</span>{' '}
      <span className="text-state-failed">-{props.removed ?? 0}</span>
    </span>
  );
}

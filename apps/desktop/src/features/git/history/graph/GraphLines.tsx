import type { GitGraphCommit } from '@mesa/core';
import type { graphLanes, LaneEdge } from './graphLanes';

/** A commit row's height, and a lane's width, in pixels. */
export const ROW = 36;
const LANE = 16;
const DOT = 4.5;
const PAD = 6;

const x = (column: number) => PAD + column * LANE + LANE / 2;
const y = (row: number) => row * ROW + ROW / 2;
export const laneColor = (color: number) => `var(--series-${color + 1})`;
export const widthOf = (columns: number) => PAD * 2 + columns * LANE;

/** One lane line: straight in a lane, otherwise a curve where it changes lane. */
function Edge(props: { edge: LaneEdge }) {
  const { fromRow, fromColumn, toRow, toColumn, color, merge } = props.edge;
  const [x1, y1, x2, y2] = [x(fromColumn), y(fromRow), x(toColumn), y(toRow)];
  const stroke = { stroke: laneColor(color), strokeWidth: 2, strokeOpacity: 0.6, fill: 'none' };
  if (x1 === x2) return <line x1={x1} y1={y1} x2={x2} y2={y2} {...stroke} />;
  /** An S-curve over one row, from this line's lane to its parent's. */
  const bend = (top: number) =>
    `C ${x1} ${top + ROW * 0.6}, ${x2} ${top + ROW * 0.4}, ${x2} ${top + ROW}`;
  // A merge line leaves for the merged branch's lane at once; a first-parent line stays in the
  // commit's lane and bends into its parent's last.
  const d = merge
    ? `M ${x1} ${y1} ${bend(y1)} L ${x2} ${y2}`
    : `M ${x1} ${y1} L ${x1} ${y2 - ROW} ${bend(y2 - ROW)}`;
  return <path d={d} {...stroke} />;
}

/** The lanes and dots of the commits beside it, a line to an older commit running off the end. */
export function GraphLines(props: {
  commits: GitGraphCommit[];
  lanes: ReturnType<typeof graphLanes>;
  current?: string;
}) {
  const { commits, lanes } = props;
  return (
    <svg
      aria-hidden
      width={widthOf(lanes.columns)}
      height={commits.length * ROW}
      className="pointer-events-none absolute top-0 left-0"
    >
      {lanes.edges.map((edge) => (
        <Edge key={`${edge.fromRow}:${edge.toRow}:${edge.toColumn}`} edge={edge} />
      ))}
      {commits.map((commit, row) => {
        const lane = lanes.rows[row] ?? { column: 0, color: 0 };
        const head = commit.refs.some((ref) => ref === 'HEAD' || ref.startsWith('HEAD -> '));
        return (
          <g key={commit.oid}>
            {props.current === commit.oid && (
              <circle
                cx={x(lane.column)}
                cy={y(row)}
                r={DOT + 3}
                fill="none"
                stroke="var(--foreground)"
                strokeOpacity={0.5}
                strokeWidth={1.5}
              />
            )}
            <circle
              cx={x(lane.column)}
              cy={y(row)}
              r={head ? DOT + 1 : DOT}
              fill={laneColor(lane.color)}
              stroke={head ? 'var(--foreground)' : 'none'}
              strokeWidth={1.5}
            />
          </g>
        );
      })}
    </svg>
  );
}

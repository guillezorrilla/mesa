import type { TreeRow } from '@mesa/core';
import type { Animal } from '@/features/bots/avatar/animalArt';
import type { Room } from '../plan/officeLayout';
import type { Dir, Plan, Seat } from '../plan/officePlan';
import { officePose, type Pose } from './officePose';

/** One character of the office: a session in its own room, or one visiting another. */
export type Member = {
  key: string;
  /** The room it is drawn in: its own, or the one it visits. */
  room: string;
  row: TreeRow;
  family: string;
  pose: Pose;
  /** A bot's Home session: its animal (`animalOf`). */
  animal?: Animal;
  /** It reports to a session at its table, or is the one they report to. */
  child: boolean;
  lead: boolean;
  reportsTo?: string;
  /** The room it came from, when it is visiting. */
  visitor?: string;
  /** Where it sits now, and the way it turns there; none while it is at ease or visiting. */
  seat?: Seat;
  face?: Dir;
};

/** What decides the plan: who sits where, room by room. Equal keys give equal plans. */
export const layoutKey = (rooms: readonly Room[]) =>
  rooms
    .map((room) => `${room.key}=${room.desks.map((desk) => `${desk.row.id}:${desk.pod}`).join()}`)
    .join('|');

/**
 * Every character of `rooms` on `plan`: each seated session, at its seat unless its pose strolls,
 * turned to the room when it waves or has news; then each room's visitors, who have no seat.
 */
export function officeMembers(
  rooms: readonly Room[],
  plan: Plan,
  animalOf?: (row: TreeRow) => Animal | undefined,
): Member[] {
  return rooms.flatMap((room) => {
    const size = new Map<string, number>();
    for (const desk of room.desks) size.set(desk.pod, (size.get(desk.pod) ?? 0) + 1);
    return [
      ...room.desks.map((desk): Member => {
        const pose = officePose(desk.row);
        const lead = desk.row.id === desk.pod;
        return {
          key: desk.row.id,
          room: room.key,
          row: desk.row,
          family: desk.family,
          pose,
          animal: animalOf?.(desk.row),
          child: !lead,
          lead: lead && (size.get(desk.pod) ?? 0) > 1,
          reportsTo: desk.reportsTo,
          seat: pose.does === 'stroll' ? undefined : plan.seats[desk.row.id],
          face: pose.does === 'wave' || pose.does === 'turn' ? 'down' : undefined,
        };
      }),
      ...room.visitors.map(
        (visitor): Member => ({
          key: `visit:${visitor.row.id}:${room.key}`,
          room: room.key,
          row: visitor.row,
          family: visitor.family,
          pose: officePose(visitor.row),
          animal: animalOf?.(visitor.row),
          child: false,
          lead: false,
          visitor: visitor.home,
        }),
      ),
    ];
  });
}

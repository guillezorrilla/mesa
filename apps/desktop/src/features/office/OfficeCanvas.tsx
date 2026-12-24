import type { TreeRow } from '@mesa/core';
import { useCallback, useEffect, useEffectEvent, useMemo, useRef } from 'react';
import { avatarParts } from '@/features/bots/avatar/avatarId';
import { useBotsContext } from '@/features/bots/useBots';
import { look } from './art/characterArt';
import { drawRoom } from './art/drawRoom';
import { paintRoom } from './art/paintRoom';
import { sheet } from './art/pixels';
import { OfficeMarker, place } from './OfficeMarker';
import { layoutKey, officeMembers } from './people/officeMembers';
import { type Actor, placeActors, settleActors, stepActors, syncActors } from './people/officeSim';
import { fittedPlan } from './plan/buildingPlan';
import type { Room } from './plan/officeLayout';
import { TILE } from './plan/officePlan';

/** The cast is kept between visits to the screen, so coming back finds everyone where they were. */
const cast = new Map<string, Actor>();
/** The layout the cast last stood on (layoutKey and its size in tiles): another one moves the furniture. */
let castLayout: string | undefined;
/** While nobody walks, the little that moves (a screen, a typing hand) is drawn this often (ms). */
const STILL_FRAME_MS = 90;

/**
 * Every project's room as one building, drawn top-down on a canvas: sessions sit at their tables
 * and type, read or wave, idle ones and visitors drift around their room, a PC lights while its
 * session works, and a robot stands by a seat per running subagent. Over each character a marker
 * follows it and opens its session. A session new to the office walks in from the entry; the
 * rest are found where they belong.
 */
export function OfficeCanvas(props: {
  rooms: readonly Room[];
  /** The pane to fill, in pixels. */
  width: number;
  height: number;
  onOpen: (id: string) => void;
  onPeek: (id: string | undefined) => void;
}) {
  const { rooms, width, height } = props;
  const seats = layoutKey(rooms);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the plan changes with who sits where (seats), not with each look's new rows.
  const { plan, zoom } = useMemo(() => fittedPlan(rooms, width, height), [seats, width, height]);
  const layout = `${plan.cols}x${plan.rows}|${seats}`;
  const named = useBotsContext()?.named;
  const members = useMemo(() => {
    const animalOf = (row: TreeRow) => {
      const bot = row.managed && row.home ? named?.(row.bot) : undefined;
      return bot && avatarParts(bot.avatar).animal;
    };
    return officeMembers(rooms, plan, animalOf);
  }, [rooms, plan, named]);
  const canvas = useRef<HTMLCanvasElement>(null);
  const markers = useRef(new Map<string, HTMLElement>());
  const register = useCallback((key: string, element: HTMLElement | null) => {
    if (element) markers.current.set(key, element);
    else markers.current.delete(key);
  }, []);
  const drawMembers = useEffectEvent(
    (ctx: CanvasRenderingContext2D, on: typeof plan, now: number) =>
      drawRoom(ctx, on, members, cast, now),
  );
  const reduced =
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  // The cast follows the members: who is new walks in, and a layout that moved the furniture
  // puts whoever was already here back in place.
  useEffect(() => {
    const here = new Set(cast.keys());
    const first = here.size === 0;
    const goals = members.map(({ key, room, seat, face }) => ({ id: key, room, seat, face }));
    syncActors(cast, goals, plan, performance.now());
    if (first || castLayout !== layout)
      placeActors(cast, plan, Math.random, (id) => first || here.has(id));
    castLayout = layout;
  }, [members, plan, layout]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: the loop reads members live; without motion there is no loop, so each change of members redraws.
  useEffect(() => {
    const ctx = canvas.current?.getContext?.('2d');
    const background = sheet(plan.cols * TILE, plan.rows * TILE);
    if (background) paintRoom(background.ctx, plan, (family) => look(family, family).shirt);
    const frame = (now: number) => {
      if (ctx) {
        ctx.clearRect(0, 0, plan.cols * TILE, plan.rows * TILE);
        if (background) ctx.drawImage(background.canvas, 0, 0);
        drawMembers(ctx, plan, now);
      }
      for (const actor of cast.values()) {
        const marker = markers.current.get(actor.id);
        if (marker) marker.style.transform = place(actor.x, actor.y, zoom);
      }
    };
    if (reduced) {
      settleActors(cast, plan, Math.random);
      frame(0);
      return;
    }
    let last = performance.now();
    let drawn = 0;
    let request = requestAnimationFrame(function tick(now) {
      stepActors(cast, plan, Math.min(0.1, (now - last) / 1000), now, Math.random);
      last = now;
      let walking = false;
      for (const actor of cast.values()) walking ||= actor.moving;
      if (walking || now - drawn >= STILL_FRAME_MS) {
        frame(now);
        drawn = now;
      }
      request = requestAnimationFrame(tick);
    });
    return () => cancelAnimationFrame(request);
  }, [plan, zoom, reduced, reduced && members]);

  return (
    <div
      data-testid="office-building"
      className="relative shrink-0 overflow-hidden rounded-md border"
      style={{ width: plan.cols * TILE * zoom, height: plan.rows * TILE * zoom }}
    >
      <canvas
        ref={canvas}
        aria-hidden
        width={plan.cols * TILE}
        height={plan.rows * TILE}
        className="absolute inset-0 size-full [image-rendering:pixelated]"
      />
      {plan.rooms.map((area) => (
        <h3
          key={area.key}
          data-testid="office-room"
          data-room={area.key}
          aria-label={`${area.label} room`}
          className="absolute rounded-sm bg-black/75 px-1.5 font-mono font-semibold text-[10px] text-white uppercase leading-4 tracking-wide"
          style={{ left: (area.col + 1) * TILE * zoom + 4, top: area.row * TILE * zoom + 2 }}
        >
          {area.label}
          <span className="ml-1.5 font-normal text-white/60">
            {members.filter((member) => member.room === area.key).length}
          </span>
        </h3>
      ))}
      {members.map((member) => (
        <OfficeMarker
          key={member.key}
          member={member}
          at={member.seat ?? plan.entry}
          zoom={zoom}
          register={register}
          onOpen={props.onOpen}
          onPeek={props.onPeek}
        />
      ))}
    </div>
  );
}

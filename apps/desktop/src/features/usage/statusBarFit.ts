/** The bar's layout as the person sets it (`appearance.statusBarLayout`). */
export type BarLayout = 'detailed' | 'compact';
/** Each layout with its name, as a picker offers them. */
export const BAR_LAYOUTS = [
  ['detailed', 'Detailed'],
  ['compact', 'Compact'],
] as const;

/** How a chip shows: every window, the one that stands for the agent, or the mark and percent alone. */
export type ChipStyle = 'detailed' | 'compact' | 'bare';

/** Below this width the bar is Compact whatever the setting (the owner's 1100 px frame, #1355). */
export const COMPACT_BELOW = 1100;
/** Below this the mini bars and labels go. */
export const BARE_BELOW = 640;
// About how wide each piece draws, in px.
const DETAILED_WINDOW = 130;
const COMPACT_CHIP = 120;
const BARE_CHIP = 64;
const MORE = 40;

/**
 * How the status bar fits its chips in `width` px, one per agent with its count of `windows`,
 * tightest first: Detailed as set while every window fits, Compact below 1100 px, then bare chips,
 * then as many bare chips as fit beside +N, the tightest kept longest.
 */
export function statusBarFit(
  width: number,
  windows: readonly number[],
  layout: BarLayout,
): { style: ChipStyle; shown: number } {
  const count = windows.length;
  const detailed = windows.reduce((sum, n) => sum + 32 + n * DETAILED_WINDOW, 0);
  if (layout === 'detailed' && width >= COMPACT_BELOW && detailed <= width)
    return { style: 'detailed', shown: count };
  if (width >= BARE_BELOW && count * COMPACT_CHIP <= width)
    return { style: 'compact', shown: count };
  if (count * BARE_CHIP <= width) return { style: 'bare', shown: count };
  return { style: 'bare', shown: Math.max(0, Math.floor((width - MORE) / BARE_CHIP)) };
}

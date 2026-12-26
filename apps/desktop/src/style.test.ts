import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';

const css = readFileSync(new URL('./style.css', import.meta.url), 'utf8');

type Colour = readonly [L: number, C: number, h: number];
type Rgb = readonly [r: number, g: number, b: number];

/** The `--name: oklch(L C h)` tokens a selector's block sets. */
function tokens(selector: string): Record<string, Colour> {
  const start = css.indexOf(`\n${selector} {`);
  if (start < 0) throw new Error(`no ${selector} block`);
  const block = css.slice(start, css.indexOf('}', start));
  return Object.fromEntries(
    [...block.matchAll(/--([\w-]+): oklch\(([\d.]+) ([\d.]+) ([\d.]+)\)/g)].map((m) => [
      m[1],
      [Number(m[2]), Number(m[3]), Number(m[4])] as Colour,
    ]),
  );
}

const light = tokens(':root');
const dark = { ...light, ...tokens(':root[data-theme="dark"]') };
const vision = (name: string) => tokens(`:root[data-color-vision="${name}"]`);
const inLight = (name: string) =>
  tokens(`:root:not([data-theme="dark"])[data-color-vision="${name}"]`);
const THEMES = { light, dark };
const MODES = {
  ...THEMES,
  'light red-green': { ...light, ...vision('red-green'), ...inLight('red-green') },
  'dark red-green': { ...dark, ...vision('red-green') },
  'light blue-yellow': { ...light, ...vision('blue-yellow'), ...inLight('blue-yellow') },
  'dark blue-yellow': { ...dark, ...vision('blue-yellow') },
};

/** An oklch colour as sRGB, clipped to its gamut. */
function rgb([L, C, h]: Colour): Rgb {
  const [a, b] = [C * Math.cos((h * Math.PI) / 180), C * Math.sin((h * Math.PI) / 180)];
  const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3;
  const encode = (v: number) => {
    const c = Math.min(1, Math.max(0, v));
    return c <= 0.0031308 ? 12.92 * c : 1.055 * c ** (1 / 2.4) - 0.055;
  };
  return [
    encode(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s),
    encode(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s),
    encode(-0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s),
  ];
}
/** `top` at `alpha` over `under`, as the browser lays a tint such as bg-state-idle/15. */
const over = (top: Rgb, alpha: number, under: Rgb) =>
  top.map((v, i) => alpha * v + (1 - alpha) * (under[i] ?? 0)) as unknown as Rgb;
function luminance(colour: Rgb) {
  const [r, g, b] = colour.map((v) =>
    v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4,
  ) as unknown as Rgb;
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
/** The WCAG contrast ratio. */
function contrast(x: Rgb, y: Rgb) {
  const [hi, lo] = [luminance(x), luminance(y)].sort((p, q) => q - p) as [number, number];
  return (hi + 0.05) / (lo + 0.05);
}

const STATES = ['working', 'waiting', 'idle', 'done', 'failed'].map((state) => `state-${state}`);
const INKS = [
  'foreground',
  'muted-foreground',
  'destructive',
  'tracker-github',
  'tracker-clickup',
  'tracker-linear',
  'issue-open',
  'issue-closed',
  ...STATES,
];
const PLAIN = ['background', 'panel', 'card', 'sidebar', 'popover', 'muted', 'track'];
const SURFACES = [...PLAIN, 'secondary', 'accent', 'picked'];

/** Each pair of `tops` on `unders` in every mode that is under `least`, with its ratio. */
function below(
  least: number,
  tops: string[],
  unders: (get: (name: string) => Rgb, top: string) => Record<string, Rgb>,
) {
  const short: string[] = [];
  for (const [mode, set] of Object.entries(MODES)) {
    const get = (name: string) => {
      const colour = (set as Record<string, Colour>)[name];
      if (!colour) throw new Error(`no --${name} in ${mode}`);
      return rgb(colour);
    };
    for (const top of tops)
      for (const [name, under] of Object.entries(unders(get, top))) {
        const ratio = contrast(get(top), under);
        if (ratio < least) short.push(`${mode}: ${top} on ${name} ${ratio.toFixed(2)}`);
      }
  }
  return short;
}
const plain = (names: string[]) => (get: (name: string) => Rgb) =>
  Object.fromEntries(names.map((name) => [name, get(name)]));

test('text, quiet text, state and tracker colours read at 4.5:1 on every surface', () => {
  expect(below(4.5, INKS, plain(SURFACES))).toEqual([]);
});

test('they read at 4.5:1 on the tints of a session card, and a state on its own badge', () => {
  const tints = [
    ['ring', 0.15],
    ['state-unread', 0.15],
    ['state-unread', 0.2],
  ] as const;
  expect(
    below(4.5, ['foreground', 'muted-foreground', ...STATES], (get) =>
      Object.fromEntries(
        tints.map(([tint, alpha]) => [
          `${tint}/${alpha * 100} on sidebar`,
          over(get(tint), alpha, get('sidebar')),
        ]),
      ),
    ),
  ).toEqual([]);
  expect(
    below(4.5, STATES, (get, state) =>
      Object.fromEntries(
        ['background', 'panel', 'card', 'sidebar', 'popover'].map((surface) => [
          `its /15 on ${surface}`,
          over(get(state), 0.15, get(surface)),
        ]),
      ),
    ),
  ).toEqual([]);
});

test("a field's edge, the unread mark and the focus ring show at 3:1", () => {
  expect(below(3, ['input', 'state-unread', 'ring'], plain(PLAIN))).toEqual([]);
  // The halo is the ring at 80%.
  const faint = Object.entries(MODES).flatMap(([mode, set]) =>
    PLAIN.filter((name) => {
      const under = rgb((set as Record<string, Colour>)[name] as Colour);
      return contrast(over(rgb(set.ring as Colour), 0.8, under), under) < 3;
    }).map((name) => `${mode}: halo on ${name}`),
  );
  expect(faint).toEqual([]);
});

test('each surface is a step from the next, and hover from picked, in both themes', () => {
  const step = (set: Record<string, Colour>, a: string, b: string) =>
    Math.abs((set[a]?.[0] ?? 0) - (set[b]?.[0] ?? 0));
  for (const set of Object.values(THEMES)) {
    expect(step(set, 'panel', 'background')).toBeGreaterThanOrEqual(0.0199);
    expect(step(set, 'sidebar', 'panel')).toBeGreaterThanOrEqual(0.0249);
    expect(step(set, 'card', 'panel')).toBeGreaterThanOrEqual(0.0299);
    expect(step(set, 'accent', 'sidebar')).toBeGreaterThanOrEqual(0.0279);
    expect(step(set, 'picked', 'accent')).toBeGreaterThanOrEqual(0.0369);
  }
  // Light has no shade above a white card, so a menu there is told by its edge and shadow.
  expect(step(dark, 'popover', 'card')).toBeGreaterThanOrEqual(0.05);
  expect(step(light, 'popover', 'border')).toBeGreaterThanOrEqual(0.12);
});

test('no two states share a colour, in any mode', () => {
  const lab = ([L, C, h]: Colour) =>
    [L, C * Math.cos((h * Math.PI) / 180), C * Math.sin((h * Math.PI) / 180)] as const;
  const alike = Object.entries(MODES).flatMap(([mode, set]) =>
    STATES.flatMap((one, at) =>
      STATES.slice(at + 1).flatMap((other) => {
        const colours = set as Record<string, Colour>;
        const [x, y] = [lab(colours[one] as Colour), lab(colours[other] as Colour)];
        const apart = Math.hypot(x[0] - y[0], x[1] - y[1], x[2] - y[2]);
        return apart < 0.04 ? [`${mode}: ${one} and ${other} ${apart.toFixed(3)}`] : [];
      }),
    ),
  );
  expect(alike).toEqual([]);
});

test('white words read on the destructive button, at rest and under the pointer', () => {
  const white: Rgb = [1, 1, 1];
  const fill = (set: Record<string, Colour>, alpha: number) =>
    over(rgb(set.destructive as Colour), alpha, rgb(set.background as Colour));
  for (const [set, alpha] of [
    [light, 1],
    [light, 0.9],
    [dark, 0.6],
    [dark, 0.5],
  ] as const)
    expect(contrast(white, fill(set, alpha))).toBeGreaterThanOrEqual(4.5);
});

import { z } from 'zod';

/** Where an attribution's package comes from: the executable's Node, npm, a Rust crate, a skill. */
export const ATTRIBUTION_SOURCES = ['node', 'npm', 'crate', 'skill'] as const;

/** `scripts/release/licenses.mjs`'s output: one entry per third-party package a release ships. */
const AttributionsSchema = z.array(
  z.object({
    name: z.string(),
    version: z.string(),
    license: z.string().min(1),
    source: z.enum(ATTRIBUTION_SOURCES),
    text: z.string(),
  }),
);
export type Attribution = z.infer<typeof AttributionsSchema>[number];

export type About = {
  version: string;
  /** The build number, or `dev` outside a release. */
  build: string;
  license: 'MIT';
  links: { docs: string; support: string; releases: string };
  attributions: Attribution[];
  /** Why `attributions` is empty, when it is. */
  note?: string;
};

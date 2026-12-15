import { z } from 'zod';

const person = z.object({ id: z.number(), login: z.string() });

/** An issue as GitHub's REST API answers it, with what the Tickets tab and an import read. */
export const githubIssueSchema = z.object({
  number: z.number(),
  title: z.string(),
  body: z.string().nullish(),
  state: z.enum(['open', 'closed']),
  html_url: z.string(),
  user: person.nullish(),
  assignees: z.array(person).nullish(),
  labels: z
    .array(z.union([z.string(), z.object({ name: z.string(), color: z.string().nullish() })]))
    .nullish(),
  milestone: z.object({ number: z.number(), title: z.string() }).nullish(),
  created_at: z.string().nullish(),
  updated_at: z.string().nullish(),
  /** Present on a pull request: GitHub's issue lists hold pull requests too. */
  pull_request: z.unknown().optional(),
});

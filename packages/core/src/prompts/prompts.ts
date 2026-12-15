import { z } from 'zod';

const SavedPromptSchema = z.strictObject({
  name: z.string().trim().min(1).max(80),
  text: z.string().min(1).max(20_000),
});
export type SavedPrompt = z.infer<typeof SavedPromptSchema>;

export type SlashCommandSource = 'builtin' | 'user' | 'project' | 'plugin' | 'skill';
export type SlashCommand = {
  name: string;
  description: string;
  argumentHint?: string;
  terminalOnly?: boolean;
  source: SlashCommandSource;
};

// The envs the Cloud Logs setup suggests for the GCP projects picked (CONTEXT.md, Cloud Logs).

/** An env the setup offers: its guessed name, the Logging filter it stands for, and why. */
export type EnvSuggestion = { name: string; filter: string; from: string };

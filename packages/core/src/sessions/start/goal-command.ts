/** The condition of a goal that opens with `/goal`: every line after it, trimmed; else undefined. */
export function goalCondition(goal: string): string | undefined {
  const command = goal.match(/^\/goal(?:\s([\s\S]*))?$/);
  return command ? (command[1] ?? '').trim() : undefined;
}

// Log entries (CONTEXT.md, Logs panel): what a local server printed, one entry per logged event,
// read from Spring Boot's console line, Rails' (Ruby's Logger), a JSON line (pino, winston, bunyan,
// zap, structlog, logrus), or any other line.

export const LOG_LEVELS = ['error', 'warn', 'info', 'debug'] as const;
export type LogLevel = (typeof LOG_LEVELS)[number];

export type ServerLogEntry = {
  /** When it was logged, as the line wrote it (else as docker stamped it); null when neither did. */
  time: string | null;
  level: LogLevel | null;
  message: string;
  /** The logger that wrote it, as Spring Boot or a JSON line names it; null when the line names none. */
  logger: string | null;
  /** The stack trace lines folded under it, null when none followed. */
  stack: string | null;
};

/** How a level is printed: its word in capitals. */
export const LEVEL_NAMES: Record<LogLevel, string> = {
  error: 'ERROR',
  warn: 'WARN',
  info: 'INFO',
  debug: 'DEBUG',
};

/**
 * An entry as text: `time` (the entry's own unless given, as the app shows a clock time) unless
 * the message starts with it (a plain line keeps its own), its level unless its message already
 * holds the word, the message, and its stack on the lines under.
 */
export function entryText(entry: ServerLogEntry, time = entry.time) {
  const level = entry.level && LEVEL_NAMES[entry.level];
  const line = [
    time && !entry.message.startsWith(time) && time,
    level && !entry.message.includes(level) && level,
    entry.message,
  ]
    .filter(Boolean)
    .join(' ');
  return entry.stack ? `${line}\n${entry.stack}` : line;
}

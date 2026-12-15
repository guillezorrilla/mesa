import { isAbsolute } from 'node:path';

/** A configured executable and literal argv template, never a shell command. */
export function validExternalArgv(argv: string[]): boolean {
  return (
    argv.length > 1 &&
    argv.length <= 16 &&
    isAbsolute(argv[0] ?? '') &&
    argv.every((arg) => arg.length > 0 && !arg.includes('\0') && !/[\r\n]/.test(arg)) &&
    (
      argv
        .slice(1)
        .join('')
        .match(/\{file\}/g) ?? []
    ).length === 1 &&
    argv.slice(1).join('').replaceAll('{file}', '').replaceAll('{line}', '').match(/[{}]/) === null
  );
}

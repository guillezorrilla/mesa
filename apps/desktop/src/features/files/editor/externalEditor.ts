const NAMES: [RegExp, string][] = [
  [/(Visual Studio Code\.app\/.*|\/)code$/, 'VS Code'],
  [/\/cursor$/, 'Cursor'],
  [/(Zed\.app\/.*\/cli|\/zed)$/, 'Zed'],
];

/** What the person calls the editor of `editor.external`, undefined while none is chosen. */
export function externalName(argv: readonly string[]) {
  const program = argv[0];
  if (!program) return undefined;
  return NAMES.find(([path]) => path.test(program))?.[1] ?? program.split('/').at(-1);
}

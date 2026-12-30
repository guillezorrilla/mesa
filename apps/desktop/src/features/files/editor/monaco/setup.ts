import * as monaco from 'monaco-editor/editor';
import EditorWorker from 'monaco-editor/editor/editor.worker?worker';
import 'monaco-editor/features/register.all';
import JsonWorker from 'monaco-editor/language/json/json.worker?worker';
// Colours only: TypeScript's own service is not loaded, so no file gets its red marks.
import 'monaco-editor/languages/definitions/register.all';
import { jsonDefaults } from 'monaco-editor/languages/features/json/register';
import { createTokenizationSupport } from 'monaco-editor/languages/features/json/tokenization';
import { BrowserClipboardService } from 'monaco-editor/platform/clipboard/browser/clipboardService';

// Everything the editor loads, kept to this one module: only loadMonaco imports it, so the app
// starts without it, and every worker comes from the app's own bundle.
self.MonacoEnvironment = {
  getWorker: (_, label) => (label === 'json' ? new JsonWorker() : new EditorWorker()),
};

// In WebKit, Monaco answers every click and key on the page, not only its own, with a clipboard write
// that waits for text, in case an extension copies later. Mesa has none, and a copy writes at once.
BrowserClipboardService.prototype.installWebKitWriteTextWorkaround = () => {};

monaco.languages.register({ id: 'json', extensions: ['.jsonc'] });
// Monaco has JSON's colours only once a JSON file is open; a block or a request body has none.
monaco.languages.registerTokensProviderFactory('json', {
  create: () => createTokenizationSupport(true),
});
// Checked against the schemas built in; one a file names on the web is never fetched.
jsonDefaults.setDiagnosticsOptions({
  validate: true,
  allowComments: true,
  comments: 'ignore',
  trailingCommas: 'ignore',
  enableSchemaRequest: false,
  schemaRequest: 'ignore',
  schemaValidation: 'warning',
});

/** Keys Mesa's window acts on: the editor's own command on each would run as well. */
const { KeyMod, KeyCode } = monaco;
const letters = Object.entries(KeyCode).flatMap(([name, code]) =>
  /^Key[A-Z]$/.test(name) && typeof code === 'number' ? [code] : [],
);
monaco.editor.addKeybindingRules(
  [
    ...letters.map((letter) => KeyMod.CtrlCmd | KeyMod.Shift | letter),
    ...[KeyCode.KeyK, KeyCode.KeyJ, KeyCode.KeyP, KeyCode.KeyN, KeyCode.Digit1].map(
      (key) => KeyMod.CtrlCmd | key,
    ),
  ]
    // Redo.
    .filter((keybinding) => keybinding !== (KeyMod.CtrlCmd | KeyMod.Shift | KeyCode.KeyZ))
    .map((keybinding) => ({ keybinding, command: null })),
);

export { monaco };

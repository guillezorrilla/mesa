// Monaco types only its public interface; these are the parts Mesa reaches inside it.
declare module 'monaco-editor/platform/clipboard/browser/clipboardService' {
  export const BrowserClipboardService: {
    prototype: { installWebKitWriteTextWorkaround: () => void };
  };
}
declare module 'monaco-editor/languages/features/json/tokenization' {
  export function createTokenizationSupport(
    comments: boolean,
  ): import('monaco-editor/editor').languages.TokensProvider;
}
declare module 'monaco-editor/editor/common/languages' {
  type State = { readonly tokenizerState: unique symbol };
  /** The rules of each language loaded; `editor.tokenize` runs them over a whole text at once. */
  export const TokenizationRegistry: {
    get(language: string):
      | {
          getInitialState: () => State;
          tokenize: (
            line: string,
            hasEOL: boolean,
            state: State,
          ) => { tokens: { offset: number; type: string }[]; endState: State };
        }
      | null
      | undefined;
  };
}

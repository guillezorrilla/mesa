// Monaco types only its public interface; setup.ts reaches this one class.
declare module 'monaco-editor/platform/clipboard/browser/clipboardService' {
  export const BrowserClipboardService: {
    prototype: { installWebKitWriteTextWorkaround: () => void };
  };
}

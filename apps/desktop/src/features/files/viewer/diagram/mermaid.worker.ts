import { drawMermaid } from './mermaid';

self.onmessage = async ({ data }: MessageEvent<{ text: string; dark: boolean }>) =>
  self.postMessage(await drawMermaid(data.text, data.dark));

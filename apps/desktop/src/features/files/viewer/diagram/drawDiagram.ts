import type { Diagram } from './mermaid';
import MermaidWorker from './mermaid.worker?worker';

/** A text made to never finish is stopped. */
const LONGEST_MS = 10_000;

/** Draws Mermaid text off the window, in a worker of its own; `stop` ends it. */
export function drawDiagram(text: string, dark: boolean, done: (drawn: Diagram) => void) {
  const worker = new MermaidWorker();
  const stop = () => {
    clearTimeout(timer);
    worker.terminate();
  };
  const end = (drawn: Diagram) => {
    stop();
    done(drawn);
  };
  const timer = setTimeout(
    () => end({ error: 'It took more than 10 seconds to draw, so it was stopped.' }),
    LONGEST_MS,
  );
  worker.onmessage = ({ data }: MessageEvent<Diagram>) => end(data);
  worker.onerror = ({ message }) => end({ error: message || 'The diagram could not be drawn.' });
  worker.postMessage({ text, dark });
  return stop;
}

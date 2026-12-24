import { AnsiLines } from '@/components/text/AnsiLines';
import { MarkdownView } from '@/components/text/MarkdownView';
import { READING } from '@/components/text/prose';
import { cn } from '@/lib/utils';
import { BytesImage } from '../BytesImage';
import { InertHtml, readsAs } from './InertHtml';
import type { Output } from './readNotebook';

const IMAGE = 'max-w-full rounded-md bg-white';

/** What a cell's last run left: its text, an image, or a table. Nothing of it runs. */
export function NotebookOutput({ output }: { output: Output }) {
  switch (output.kind) {
    case 'image':
      return <BytesImage type={output.type} bytes={output.bytes} alt="Output" className={IMAGE} />;
    case 'svg':
      return <BytesImage type="image/svg+xml" text={output.text} alt="Output" className={IMAGE} />;
    case 'markdown':
      return (
        <div className={READING}>
          <MarkdownView text={output.text} />
        </div>
      );
    case 'html':
      if (readsAs(output.text))
        return (
          <div className={cn(READING, 'overflow-x-auto')}>
            <InertHtml html={output.text} />
          </div>
        );
      return <Lines text={output.plain || 'This output is a page that Mesa does not run.'} />;
    default:
      return <Lines text={output.text} />;
  }
}

const Lines = ({ text }: { text: string }) =>
  text && (
    <AnsiLines lines={text.replace(/\n$/, '').split('\n')} className="max-h-96 overflow-auto" />
  );

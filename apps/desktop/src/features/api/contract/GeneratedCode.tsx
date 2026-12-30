import { Copy } from 'lucide-react';
import { ColouredCode } from '@/components/text/markdown/ColouredCode';
import { Button } from '@/components/ui/button';
import { useCopyText } from '@/lib/calls/useCopyText';

/** Generated source to read and copy before it is exported. */
export function GeneratedCode(props: { title: string; language: string; code: string }) {
  const { title, language, code } = props;
  const copy = useCopyText();
  return (
    <section className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-2">
      <div className="flex items-center justify-between gap-2">
        <h3 className="font-medium">{title}</h3>
        <Button type="button" size="sm" variant="outline" onClick={() => void copy(code, title)}>
          <Copy aria-hidden />
          Copy
        </Button>
      </div>
      <div className="max-h-80 select-text overflow-auto rounded-md border bg-background p-3 font-mono text-xs leading-6">
        <ColouredCode
          language={language}
          code={code}
          aria-label={title}
          tabIndex={0}
          className="outline-none focus-visible:ring-2"
        />
      </div>
    </section>
  );
}

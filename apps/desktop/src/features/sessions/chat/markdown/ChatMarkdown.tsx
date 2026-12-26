import { Fragment, lazy, type ReactNode, Suspense, use } from 'react';
import { MarkdownView } from '@/components/text/MarkdownView';
import { InlineDiagram } from '@/features/files/viewer/diagram/InlineDiagram';
import { ChatReading } from '../reading/reading';
import { blocks } from './blocks';
import { ChatTable } from './ChatTable';

const Equation = lazy(() => import('./Equation').then((module) => ({ default: module.Equation })));
const math = (text: string, display: boolean) => (
  <Suspense fallback={text}>
    <Equation text={text} display={display} />
  </Suspense>
);
const block = (code: string, language: string) =>
  language === 'mermaid' && <InlineDiagram text={code} />;
const table = (children: ReactNode) => <ChatTable>{children}</ChatTable>;

type Props = React.ComponentProps<typeof MarkdownView>;

// The compiler can reuse the Markdown subtree for each unchanged string, even
// when a new tail makes the parent build a different array.
function Part({ text, link, image, code, onCopyCode }: Props) {
  const { settings, save } = use(ChatReading);
  return (
    <MarkdownView
      text={text}
      link={link}
      image={image}
      code={code}
      onCopyCode={onCopyCode}
      math={math}
      block={block}
      table={table}
      wrap={settings.wrap}
      onWrap={() => save({ wrap: !settings.wrap })}
    />
  );
}

export function ChatMarkdown({ text, streaming, ...parts }: Props & { streaming?: boolean }) {
  return blocks(text, !!streaming).map((part, index) => (
    <Fragment key={part.start}>
      {index > 0 && '\n'}
      <Part {...parts} text={part.text} />
    </Fragment>
  ));
}

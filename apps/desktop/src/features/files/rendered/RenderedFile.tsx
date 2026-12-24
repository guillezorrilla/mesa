import {
  type ReactNode,
  type Ref,
  useEffect,
  useEffectEvent,
  useImperativeHandle,
  useRef,
} from 'react';
import { TextLink } from '@/components/controls/TextLink';
import { MarkdownView } from '@/components/text/MarkdownView';
import { READING } from '@/components/text/prose';
import { cn } from '@/lib/utils';
import { decoded, fileOfHref, isPage, isWeb } from '../fileHref';
import type { FileBuffer } from '../tabs/buffer';
import type { FileTabs } from '../tabs/fileTabs';
import type { FileTab } from '../tabs/tab';
import { FileImage } from '../viewer/FileImage';
import { FindBar } from './FindBar';
import { Outline } from './Outline';
import { RenderedMenu } from './RenderedMenu';
import { lineOf } from './sourceOf';
import { useFind } from './useFind';
import { useModelText } from './useModelText';
import { headingAt, useOutline } from './useOutline';
import { usePlaceKept } from './usePlaceKept';

export type Rendered = { find: () => void };

/** A document's own sizes over a chat's: its headings are larger. */
const PAGE =
  '[&_h1]:mt-8 [&_h1]:text-2xl [&_h2]:mt-8 [&_h2]:text-xl [&_h3]:text-base [&>:first-child]:mt-0';

/** A Markdown file as it reads. It never writes the file: an edit is made in its source. */
export function RenderedFile(props: {
  ref?: Ref<Rendered>;
  tabs: FileTabs;
  tab: FileTab;
  project: string;
  buffer: FileBuffer;
  outline: boolean;
  onCopy: (text: string, what: string) => void;
  /** Opens a web address where the setting says; none leaves it to the system's browser. */
  onWebLink?: (url: string) => void;
}) {
  const { tabs, tab, buffer, project, onCopy, onWebLink } = props;
  const { id, checkout } = tab;
  const text = useModelText(buffer.model);
  const scroller = useRef<HTMLDivElement>(null);
  const article = useRef<HTMLElement>(null);
  const find = useFind(article);
  const outline = useOutline(scroller, article, text);
  const keepPlace = usePlaceKept({ scroller, article, text, buffer });
  useImperativeHandle(props.ref, () => ({ find: find.show }));

  // Opened from the keyboard, it takes it, as the editor does.
  const takeKeyboard = useEffectEvent(() => {
    scroller.current?.focus();
    tabs.jumped(id);
  });
  useEffect(() => {
    if (tab.jump) takeKeyboard();
  }, [tab.jump]);

  const open = (path: string) => void tabs.open({ checkout, path });
  const link = (href: string, children: ReactNode) => {
    if (isPage(href)) {
      const follow = onWebLink && (() => onWebLink(href));
      return (
        <TextLink href={href} onOpen={follow}>
          {children}
        </TextLink>
      );
    }
    const path = fileOfHref(href, tab.path);
    const follow = path
      ? () => open(path)
      : href.startsWith('#') &&
        (() => headingAt(outline.headings, decoded(href.slice(1)))?.element.scrollIntoView());
    return (
      follow && (
        <TextLink href={href} onOpen={follow}>
          {children}
        </TextLink>
      )
    );
  };
  const image = (src: string, alt: string) => {
    const path = isWeb(src) ? undefined : fileOfHref(src, tab.path);
    return (
      path && (
        <FileImage project={project} file={{ checkout, path }} alt={alt} onOpen={() => open(path)}>
          {link(src, alt || src)}
        </FileImage>
      )
    );
  };
  return (
    <div className="flex min-h-0 flex-1">
      {props.outline && <Outline headings={outline.headings} current={outline.current} />}
      <div className="flex min-w-0 flex-1 flex-col">
        {find.open && (
          <FindBar
            find={find}
            onClose={() => {
              find.close();
              scroller.current?.focus();
            }}
          />
        )}
        <RenderedMenu text={text} onCopy={onCopy} onEdit={(line) => tabs.edit(id, line)}>
          {/* biome-ignore lint/a11y/noStaticElementInteractions: Edit, in the header and the menu, does what a double click does. */}
          <div
            ref={scroller}
            data-testid="markdown-preview"
            // biome-ignore lint/a11y/noNoninteractiveTabindex: the arrow keys scroll it.
            tabIndex={0}
            className="min-h-0 flex-1 overflow-auto px-6 py-5 outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:ring-inset"
            onScroll={() => {
              keepPlace();
              outline.onScroll();
            }}
            onDoubleClick={({ target }) => {
              const held = target instanceof Element && target.closest('button, a, summary');
              const line = held ? undefined : lineOf(target, text);
              if (line) tabs.edit(id, line);
            }}
          >
            <article ref={article} className={cn(READING, PAGE, 'mx-auto max-w-[720px]')}>
              <MarkdownView
                text={text}
                sourced
                link={link}
                image={image}
                onCopyCode={(code) => onCopy(code, 'the code')}
              />
            </article>
          </div>
        </RenderedMenu>
      </div>
    </div>
  );
}

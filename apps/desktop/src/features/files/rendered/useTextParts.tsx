import { lazy, type ReactNode, Suspense } from 'react';
import { TextLink } from '@/components/controls/TextLink';
import type { MarkdownParts } from '@/components/text/markdown/markdownParts';
import { fileOfHref, isPage, isWeb } from '../fileHref';
import type { FileTarget } from '../tabs/tab';
import { FileImage } from '../viewer/FileImage';

const InlineDiagram = lazy(() =>
  import('../viewer/diagram/InlineDiagram').then((module) => ({ default: module.InlineDiagram })),
);

/** How the text of a file draws its links, its images and its diagrams, from the folder the file is in. */
export function useTextParts(props: {
  project: string;
  file: FileTarget;
  onOpen: (path: string) => void;
  /** Opens a web address where the setting says; none leaves it to the system's browser. */
  onWebLink?: (url: string) => void;
  /** Goes to a heading of the text itself (`#words`); none leaves such a link as its words. */
  onHeading?: (href: string) => void;
}) {
  const { project, file, onOpen, onWebLink, onHeading } = props;
  const { checkout } = file;
  const link = (href: string, children: ReactNode) => {
    const path = isPage(href) ? undefined : fileOfHref(href, file.path);
    const follow = isPage(href)
      ? onWebLink && (() => onWebLink(href))
      : path
        ? () => onOpen(path)
        : href.startsWith('#') && onHeading && (() => onHeading(href));
    return (
      (follow || isPage(href)) && (
        <TextLink href={href} onOpen={follow || undefined}>
          {children}
        </TextLink>
      )
    );
  };
  const image = (src: string, alt: string) => {
    const path = isWeb(src) ? undefined : fileOfHref(src, file.path);
    return (
      path && (
        <FileImage
          project={project}
          file={{ checkout, path }}
          alt={alt}
          onOpen={() => onOpen(path)}
        >
          {link(src, alt || src)}
        </FileImage>
      )
    );
  };
  const block = (code: string, language: string) =>
    language === 'mermaid' && (
      <Suspense fallback={<pre>{code}</pre>}>
        <InlineDiagram text={code} />
      </Suspense>
    );
  return { link, image, block } satisfies MarkdownParts;
}

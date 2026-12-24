import type { ReactNode, RefObject } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import type { Place } from '../../tabs/places';
import { HeaderControls } from '../HeaderControls';
import { type Size, useZoom } from '../zoom/useZoom';
import { ZoomControls } from '../zoom/ZoomControls';
import { ZoomPane } from '../zoom/ZoomPane';
import { PdfPage } from './PdfPage';
import './pdfText.css';
import { usePdf } from './usePdf';

/** The space around each page, which grows with it so the point under the cursor stays there. */
const GAP = 16;
const fitWidth = (size: Size, box: Size) => box.width / (size.width + 2 * GAP);

/** A PDF as its pages, one under the other, fitted to the width. Nothing in it runs or can be pressed. */
export function PdfViewer(props: {
  name: string;
  /** In base64. */
  bytes: string;
  file: string;
  place: RefObject<Place | null>;
  children: ReactNode;
  /** Opens it in the Mac's own app, for one that is not read here. */
  launch: ReactNode;
}) {
  const read = usePdf(props.bytes);
  const pdf = read?.pdf;
  const zoom = useZoom({ file: props.file, size: pdf?.size, fit: fitWidth, place: props.place });
  const { scale } = zoom;
  const count = pdf?.document.numPages ?? 0;
  return (
    <>
      <HeaderControls>
        {count > 0 && (
          <span className="mr-2 hidden whitespace-nowrap text-muted-foreground text-xs @2xl:inline">
            {count === 1 ? '1 page' : `${count} pages`}
          </span>
        )}
        <ZoomControls zoom={zoom} />
        {props.children}
      </HeaderControls>
      <ZoomPane zoom={zoom} label={props.name} className="bg-muted/40 [scrollbar-gutter:stable]">
        {pdf ? (
          <div
            ref={zoom.sheet}
            className="mx-auto flex w-max flex-col items-center"
            style={{ gap: GAP * scale, padding: GAP * scale }}
          >
            {Array.from({ length: count }, (_, index) => (
              <PdfPage
                // biome-ignore lint/suspicious/noArrayIndexKey: a page is its number.
                key={index}
                document={pdf.document}
                number={index + 1}
                size={pdf.size}
                scale={scale}
              />
            ))}
          </div>
        ) : (
          <CenteredState
            alert={Boolean(read?.error)}
            message={read?.error ?? 'Opening the PDF...'}
            action={read?.error && props.launch}
          />
        )}
      </ZoomPane>
    </>
  );
}

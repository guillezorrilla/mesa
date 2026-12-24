# ADR-0059: A file viewer draws a file and never runs it

Status: accepted
Date: 2026-12-24

## Context

Issue #1573 opens PDFs, sounds, films, tables, Mermaid diagrams and notebooks in a File tab. Each may come from a repository nobody vouches for, and three of them (PDF, Mermaid, notebook output) are formats that can carry scripts, links and remote addresses. The app's window has no content security policy that would stop those, and it can call every Mesa command, so the guard has to be how each file is drawn. An HTML preview needs a page that runs, and has its own sandbox (ADR-0056); these do not.

## Decision

- **A viewer makes pictures and plain elements, never the file's own.** No viewer puts markup from a file into the page.
- **PDF: `pdfjs-dist` (Apache-2.0), its core only.** Each page is painted on a canvas with the words laid over it to select. The annotation layer, which makes links and fields, and the scripting engine are not loaded, so a link in a PDF is only its picture. Its fonts, character maps and decoders are files of the app.
- **Mermaid: `mermaid` (MIT) in a worker, in its strict mode, shown as an image.** The worker has no page to reach, is ended after 10 seconds, and what it makes is only ever the source of an `<img>`, where an SVG runs no script and loads nothing. An SVG file is drawn the same way.
- **Notebook: HTML output is read in a document of its own and made again** from a list of text and table elements, with no attribute but a cell's spans. Its images and SVGs are `<img>`, its Markdown is `MarkdownView`.
- **Tables are read by Rust** (`mesa files table`, the `csv` crate, MIT or Unlicense), a page of rows at a time, so a long file never becomes one long page.
- **Each viewer loads with the first file of its kind** (`viewer/lazyViewers.ts`), and draws its controls into the header's line (`viewer/HeaderControls.tsx`).

## Evidence

Hostile fixtures for each format are in the tests beside each viewer. In the real app on Chromium, a PDF with a link and an opening script, a diagram that asks for the loose mode, an SVG with a script, a remote image and a frame, and a notebook with all of these made no request and ran nothing.

Strict mode lets a remote picture in a diagram through (`A@{ img: "https://..." }`), so the `<img>` is what stops it. In a `WKWebView`, the app's own engine, an SVG in an `<img>` that named a remote picture, style sheet, fill and embedded page element asked a local server for none of them, while a plain picture beside it was asked for.

`vite build` of `apps/desktop` on 2026-12-24, before (`main`) and after:

| Loaded | Before | After |
| --- | --- | --- |
| At start, all JavaScript | 3,708.8 kB (gzip 1,165.4) | 3,707.6 kB (gzip 1,169.5) |
| With the first PDF | none | 1,874.1 kB (gzip 583.8), 1,232.9 of it a worker |
| With the first diagram | none | 267.0 kB (gzip 97.1), 264.6 of it a worker |
| With the first table | none | 7.6 kB (gzip 3.5) |
| With the first notebook | none | 7.2 kB (gzip 3.3) |
| With the first sound or film | none | 1.3 kB (gzip 0.8) |

## Considered

- **WebKit's own PDF view in a frame**: no code to ship, but its zoom and scroll cannot be kept or put in the header, and links in it can be pressed.
- **pdf.js's own viewer components**: they bring the annotation and form layers this leaves out.
- **Notebook HTML in a sandboxed frame**: safe too, but each output would be a page with a height of its own to follow, for what is nearly always a table.

## Consequences

- A link in a PDF or a diagram cannot be followed, and a PDF's form cannot be filled in; Open in default app does both.
- Charts a notebook draws with a script show their saved picture or text instead.
- The app on disk grows by about 8 MB.

import mermaid from 'mermaid';

export type Diagram = { svg: string } | { error: string };

/** An SVG with its own size in place of its container's, so it has one as an image. */
const sized = (svg: string) =>
  svg.replace(/^<svg[^>]*>/, (root) => {
    const [, width, height] = /viewBox="\S+ \S+ (\S+) (\S+)"/.exec(root) ?? [];
    if (!width || !height) return root;
    return root
      .replace(/ (width|height)="[^"]*"/g, '')
      .replace('<svg', `<svg width="${width}" height="${height}"`);
  });

/**
 * Draws Mermaid text as an SVG with its colours in it. Mermaid needs no page for that: it runs in a
 * worker, in its strict mode, which the text cannot change. What it makes is only ever an image.
 */
export async function drawMermaid(text: string, dark: boolean): Promise<Diagram> {
  mermaid.initialize({
    startOnLoad: false,
    securityLevel: 'strict',
    theme: dark ? 'dark' : 'default',
    output: { cssVariables: false },
  });
  try {
    return { svg: sized((await mermaid.render('diagram', text)).svg) };
  } catch (error) {
    return { error: error instanceof Error ? error.message : String(error) };
  }
}

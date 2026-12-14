// Synthetic saved pages shaped like blogs, docs, news and GitHub pages. Invented content only.
// node gen.mjs <seed> <count> > corpus.jsonl
const [seed0 = 1, count = 50] = process.argv.slice(2).map(Number);
let s = seed0 >>> 0 || 1;
const rnd = () => ((s = (s * 1103515245 + 12345) >>> 0) / 4294967296);
const pick = a => a[Math.floor(rnd() * a.length)];
const chance = p => rnd() < p;
const int = (a, b) => a + Math.floor(rnd() * (b - a + 1));
const WORDS = 'river lantern orbit cedar maple quartz signal harbor meadow copper ember falcon granite willow pixel vector kernel socket buffer thread module packet cache render widget sprout pebble canyon breeze glacier tundra coral marble anchor beacon compass prism ledger summit valley'.split(' ');
const word = () => pick(WORDS);
const words = n => Array.from({ length: n }, word).join(' ');
const sentence = () => { const w = words(int(5, 14)); return w[0].toUpperCase() + w.slice(1) + pick(['.', '.', '.', '?', '!']); };
const para = () => Array.from({ length: int(1, 5) }, sentence).join(' ');
const esc = t => t.replace(/&/g, '&amp;').replace(/</g, '&lt;');
const title = () => { const w = words(int(2, 6)); return w[0].toUpperCase() + w.slice(1); };
const slug = t => t.toLowerCase().replace(/[^a-z0-9]+/g, '-');
const inline = () => {
  const parts = [];
  for (let i = 0, n = int(1, 4); i < n; i++) {
    const r = rnd();
    if (r < 0.5) parts.push(esc(para()));
    else if (r < 0.6) parts.push('<strong>' + words(int(1, 3)) + '</strong>');
    else if (r < 0.7) parts.push('<em>' + words(int(1, 3)) + '</em>');
    else if (r < 0.8) parts.push('<code>' + word() + '()</code>');
    else if (r < 0.9) parts.push('<a href="' + pick(['/', 'https://example.org/', '../', '']) + slug(words(2)) + '">' + words(int(1, 3)) + '</a>');
    else parts.push(esc(sentence()) + ' &amp; ' + word());
  }
  return parts.join(' ');
};
const block = () => {
  const r = rnd();
  if (r < 0.45) return '<p>' + inline() + '</p>';
  if (r < 0.55) return '<h2' + (chance(0.5) ? ' id="' + slug(words(2)) + '"' : '') + '>' + title() + '</h2>';
  if (r < 0.6) return '<h3>' + title() + '</h3>';
  if (r < 0.68) { const t = pick(['ul', 'ol']); return '<' + t + '>' + Array.from({ length: int(2, 5) }, () => '<li>' + inline() + '</li>').join('') + '</' + t + '>'; }
  if (r < 0.74) return '<pre><code' + (chance(0.5) ? ' class="language-' + pick(['js', 'rust', 'python']) + '"' : '') + '>' + Array.from({ length: int(1, 4) }, () => esc(word() + '(' + word() + ') { return ' + int(1, 99) + '; }')).join('\n') + '</code></pre>';
  if (r < 0.78) return '<blockquote><p>' + inline() + '</p></blockquote>';
  if (r < 0.83) return '<figure><img src="/images/' + slug(words(2)) + '.png" alt="' + words(int(2, 4)) + '"' + (chance(0.5) ? ' width="' + int(300, 900) + '" height="' + int(200, 600) + '"' : '') + '>' + (chance(0.6) ? '<figcaption>' + esc(sentence()) + '</figcaption>' : '') + '</figure>';
  if (r < 0.87) { const cols = int(2, 4); return '<table><thead><tr>' + Array.from({ length: cols }, () => '<th>' + title() + '</th>').join('') + '</tr></thead><tbody>' + Array.from({ length: int(1, 4) }, () => '<tr>' + Array.from({ length: cols }, () => '<td>' + words(int(1, 3)) + '</td>').join('') + '</tr>').join('') + '</tbody></table>'; }
  if (r < 0.9) return '<hr>';
  if (r < 0.95) return '<div class="' + pick(['note', 'callout', 'tip', 'warning', 'admonition note']) + '"><p>' + inline() + '</p></div>';
  return '<p>' + inline() + '<br>' + inline() + '</p>';
};

// WIDE=1: every Defuddle feature appears often (footnotes, callouts, SVG, math, base, noscript, React streaming, srcset, figures).
const WIDE = process.env.WIDE === '1';
let fcount = 0; // cycles every feature evenly: the LCG ties pick() to the page family
const feature = () => { const n = int(1, 3), t = esc(sentence()); const fs = ([
  // footnotes, one markup per kind Defuddle knows
  '<p>' + t + '<sup id="fnref:' + n + '"><a href="#fn:' + n + '" class="footnote-ref">' + n + '</a></sup></p><div class="footnotes"><hr><ol><li id="fn:' + n + '"><p>' + esc(sentence()) + ' <a href="#fnref:' + n + '" class="reversefootnote">&#8617;</a></p></li></ol></div>',
  '<p>' + t + '<a href="#fn' + n + '" class="footnote-ref" id="fnref' + n + '" role="doc-noteref"><sup>' + n + '</sup></a></p><section class="footnotes" role="doc-endnotes"><ol><li id="fn' + n + '"><p>' + esc(sentence()) + '<a href="#fnref' + n + '" class="footnote-back" role="doc-backlink">↩︎</a></p></li></ol></section>',
  '<p>' + t + '<a class="footnote-anchor" href="#footnote-' + n + '" id="footnote-anchor-' + n + '">' + n + '</a></p><div class="footnote" data-component-name="FootnoteToDOM"><a id="footnote-' + n + '" href="#footnote-anchor-' + n + '" class="footnote-number">' + n + '</a><div class="footnote-content"><p>' + esc(sentence()) + '</p></div></div>',
  '<p>' + t + '<a href="#_ftn' + n + '" name="_ftnref' + n + '">[' + n + ']</a></p><p><a href="#_ftnref' + n + '" name="_ftn' + n + '">[' + n + ']</a> ' + esc(sentence()) + '</p>',
  '<p>' + t + '<sup data-fn="f' + n + '" class="fn"><a href="#f' + n + '" id="f' + n + '-link">' + n + '</a></sup></p><ol class="wp-block-footnotes"><li id="f' + n + '">' + esc(sentence()) + ' <a href="#f' + n + '-link">↩︎</a></li></ol>',
  '<p>' + t + '<sup class="footnote-reference"><a href="#n' + n + '">' + n + '</a></sup></p><div class="footnote-definition" id="n' + n + '"><sup class="footnote-definition-label">' + n + '</sup><p>' + esc(sentence()) + '</p></div>',
  '<p>' + t + '<label for="sn-' + n + '" class="margin-toggle sidenote-number"></label><input type="checkbox" id="sn-' + n + '" class="margin-toggle"><span class="sidenote">' + esc(sentence()) + '</span></p>',
  '<p>' + t + '<span class="footnote-container"><span class="footnote">' + esc(sentence()) + '</span></span></p>',
  '<p>' + t + '<sup class="footnoteref"><a id="footnoteref-' + n + '" href="javascript:;" class="footnoteref">' + n + '</a></sup></p><div class="footnotes-footer"><div class="title">Footnotes</div><div class="footnote-footer" id="footnote-' + n + '"><a href="javascript:;">' + n + '</a>. ' + esc(sentence()) + '</div></div>',
  '<p>' + t + '<a href="#cite_note-' + n + '"><sup>[' + n + ']</sup></a></p><h2>Notes</h2><ol><li id="cite_note-' + n + '">' + esc(sentence()) + '</li></ol>',
  '<p>' + t + '<sup><a href="#ftnt' + n + '" id="ftnt_ref' + n + '">[' + n + ']</a></sup></p><div><p id="ftnt' + n + '"><a href="#ftnt_ref' + n + '">[' + n + ']</a> ' + esc(sentence()) + '</p></div>',
  '<p>' + t + '</p><p class="footnote">' + n + '. ' + esc(sentence()) + '</p>',
  // callouts, every kind
  '<div class="markdown-alert markdown-alert-' + pick(['note', 'tip', 'important', 'warning', 'caution']) + '"><p class="markdown-alert-title"><svg class="octicon" width="16" height="16"><path d="M0 0h16v16H0z"></path></svg>' + word() + '</p><p>' + inline() + '</p></div>',
  '<aside class="callout callout-' + pick(['info', 'warning', 'tip']) + '"><div class="callout-content"><p>' + inline() + '</p></div></aside>',
  '<div class="admonition ' + pick(['info', 'warning', 'note', 'tip', 'danger', 'example', 'other']) + '"><p class="admonition-title">' + pick([title(), '']) + '</p>' + pick(['<div class="admonition-content"><p>' + inline() + '</p></div>', '<p>' + inline() + '</p>']) + '</div>',
  '<div class="alert alert-' + pick(['info', 'warning', 'danger', 'success']) + pick(['', ' alert-dismissible']) + '" role="alert">' + pick(['<h4 class="alert-heading">' + title() + '</h4>', '']) + '<p>' + inline() + '</p></div>',
  '<div class="callout ' + pick(['is-collapsed', 'is-collapsible']) + '" data-callout="' + pick(['note', 'quote', 'bug']) + '"><div class="callout-title"><div class="callout-title-inner">' + title() + '</div><div class="callout-fold"></div></div><div class="callout-content" style="display: none;"><p>' + inline() + '</p></div></div>',
  // SVG
  '<figure><svg viewBox="0 0 100 50" xmlns="http://www.w3.org/2000/svg"><title>' + words(2) + '</title><rect x="1" y="1" width="' + int(10, 90) + '" height="40" fill="#cde"></rect><text x="5" y="30">' + word() + '</text></svg><figcaption>' + esc(sentence()) + '</figcaption></figure>',
  '<p>' + t + ' <svg class="icon" aria-hidden="true" viewBox="0 0 8 8"><use href="#i"></use></svg></p>',
  '<svg width="200" height="100"><circle cx="50" cy="50" r="' + int(5, 40) + '"></circle><g><line x1="0" y1="0" x2="100" y2="100"></line></g></svg>',
  // math: MathML, KaTeX, MathJax
  '<p>' + t + ' <math><mi>x</mi><mo>=</mo><mfrac><mi>a</mi><mi>b</mi></mfrac></math></p>',
  '<math display="block"><semantics><mrow><msup><mi>e</mi><mi>x</mi></msup></mrow><annotation encoding="application/x-tex">e^x</annotation></semantics></math>',
  '<p>' + t + ' <span class="katex"><span class="katex-mathml"><math><semantics><mrow><msup><mi>' + pick(['x', 'y']) + '</mi><mn>2</mn></msup></mrow><annotation encoding="application/x-tex">' + pick(['x', 'y']) + '^2</annotation></semantics></math></span><span class="katex-html" aria-hidden="true"><span class="base">x2</span></span></span></p>',
  '<span class="katex-display"><span class="katex"><span class="katex-mathml"><math display="block"><semantics><mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow><annotation encoding="application/x-tex">a+b</annotation></semantics></math></span></span></span>',
  '<p>' + t + ' <script type="math/tex">\\alpha + ' + n + '</script></p>',
  '<script type="math/tex; mode=display">\\sum_{i=1}^{' + n + '} i</script>',
  '<p><mjx-container class="MathJax" jax="CHTML"><mjx-math class="MJX-TEX"><mjx-mi>x</mjx-mi></mjx-math><mjx-assistive-mml><math><mi>x</mi></math></mjx-assistive-mml></mjx-container> ' + t + '</p>',
  '<p>' + t + ' <span class="math inline">\\(x_' + n + '\\)</span></p>',
  // noscript, srcset forms, figure shapes
  '<figure><img src="data:image/gif;base64,R0lGODlhAQABAAAAACw=" data-src="/m/lazy-' + word() + '.jpg" alt="' + word() + '"><noscript><img src="/m/real-' + word() + '.jpg" alt="' + word() + '"></noscript></figure>',
  '<p><noscript><img src="/m/ns-' + word() + '.jpg" alt=""></noscript>' + t + '</p>',
  '<noscript><p>' + t + '</p></noscript>',
  '<p><img data-src="/m/d-' + word() + '.jpg" data-srcset="/m/d-1.jpg 1x, /m/d-2.jpg 2x" class="lazyload" alt="' + word() + '"></p>',
  '<picture><source srcset="/m/p.avif" type="image/avif"><source srcset="/m/p-1.webp 1x, /m/p-2.webp 2x" type="image/webp"><img src="/m/p.jpg" alt="' + word() + '"></picture>',
  '<p><img srcset="/m/q.jpg" alt="' + word() + '"></p>',
  '<p><img srcSet="/m/r-480.jpg 480w,/m/r-960.jpg 960w" sizes="(max-width: 600px) 480px, 960px" src="/m/r.jpg" alt="' + word() + '"></p>',
  '<figure><a href="/m/big-' + word() + '.jpg"><img src="/m/small.jpg" alt="' + word() + '"></a><figcaption><p>' + esc(sentence()) + '</p></figcaption></figure>',
  '<figure><div class="img-wrap"><img src="/m/w.jpg" alt="' + word() + '"></div><figcaption>' + esc(sentence()) + ' <a href="/credit">' + word() + '</a></figcaption></figure>',
  '<figure><picture><source srcset="/m/f.webp"><img src="/m/f.jpg" alt="' + word() + '"></picture></figure>',
  '<figure><img src="/m/c.jpg" alt=""><p class="caption">' + esc(sentence()) + '</p></figure>',
  '<div class="wp-caption"><img src="/m/wp.jpg" alt="' + word() + '"><p class="wp-caption-text">' + esc(sentence()) + '</p></div>',
  '<figure><blockquote><p>' + inline() + '</p></blockquote><figcaption>' + title() + '</figcaption></figure>',
]); return fs[fcount++ % fs.length]; };
let hcount = 0, bcount = 0; // counters, not chance(): the LCG ties chance() at a fixed call to the page family
const headExtra = () => (WIDE && hcount++ % 7 === 3 ? '<base href="' + pick(['https://static.example.net/sub/', '/root/', '../']) + '">' : '');
const bodyExtra = () => (WIDE && bcount++ % 11 === 4 ? '<template id="B:0"></template><div hidden id="S:0"><p>' + esc(sentence()) + '</p></div><script>$RC("B:0","S:0")</script>' : '');
const ghMeta = () => (WIDE ? '<meta name="expected-hostname" content="github.com">' : '');
const clutter = () => pick([
  '<figure><img src="https://cdn.example.com/cover.jpg" srcset="https://cdn.example.com/cover-480.jpg 480w, https://cdn.example.com/cover-1200.jpg 1200w" alt="' + word() + '"></figure>',
  '<p><img src="https://cdn.example.com/cover.jpg" alt="' + word() + '"> ' + esc(sentence()) + '</p>',
  '<figure><img src="/m/' + word() + '.jpg" alt="Same"><img src="/m/' + word() + '.jpg?w=1200" alt="Same"><figcaption>' + words(3) + '</figcaption></figure>',
  '<figure><img src="/m/a.jpg"><img src="/m/b.jpg" srcset="/m/b-2.jpg 2x"></figure>',
  '<p><img src="/m/y.jpg" alt="Twin"> <img src="/m/y.jpg?width=900" alt="Twin"></p>',
  '<p><img src="/m/z.jpg" alt=""><a href="/m/z.jpg"><img src="/m/z-thumb.jpg" alt=""></a> ' + esc(sentence()) + '</p>',
  '<p><a href="javascript:void(0)" onclick="go()">' + word() + '</a> ' + esc(sentence()) + '</p>',
  '<p><img srcset="/m/s-480.jpg 480w, /m/s-960.jpg 960w" src="/m/s.jpg" alt="' + word() + '"></p>',
  '<p><img srcset="/m/t.jpg, /m/t-2.jpg 2x" alt="' + word() + '"></p>',
  '<video poster="/m/p.jpg" src="/m/v.mp4"></video>',
  '<p><a href="\'/quoted/' + word() + '\'">' + word() + '</a> <a href="#sec">' + word() + '</a> <a href="?page=2">' + word() + '</a> <a href="../up/' + word() + '">' + word() + '</a></p>',
  '<p><img src="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==" alt="dot"> ' + esc(sentence()) + '</p>',
  '<div style="display:none"><p>' + esc(sentence()) + '</p></div>',
  '<div class="hidden md:block"><p>' + esc(sentence()) + '</p></div>',
  '<span class="sm:hidden">' + words(2) + '</span>',
  '<div aria-hidden="true">' + words(3) + '</div>',
  '<div class="ad-slot"><a href="https://ads.example/x">' + words(3) + '</a></div>',
  '<div id="cookie-banner" role="dialog"><p>We use cookies.</p><button>Accept</button></div>',
  '<div class="share"><a href="https://twitter.com/' + word() + '">Twitter</a> <a href="https://facebook.com/' + word() + '">Facebook</a></div>',
  '<p>' + esc(sentence()) + ' <button class="tooltip">' + word() + '</button> ' + esc(sentence()) + '</p>',
  '<div class="author-bio"><p>' + title() + ' writes about ' + words(3) + '.</p><a href="https://linkedin.com/in/' + word() + '">LinkedIn</a></div>',
  '<div class="promo"><p>' + esc(sentence()) + '</p></div>',
  '<section><h2>Related articles</h2><ul><li><a href="/r1">' + title() + '</a></li><li><a href="/r2">' + title() + '</a></li><li><a href="/r3">' + title() + '</a></li></ul></section>',
  '<div class="wp-block-group"><p>' + inline() + '</p></div>',
  '<div><!-- note --><p>' + inline() + '</p></div>',
  '<p>' + word() + '<wbr>' + word() + ' <img src="/icons/' + word() + '.png" width="16" height="16" alt=""> ' + esc(sentence()) + '</p>',
  '<p><img alt="' + word() + '"> <img src="data:image/gif;base64,R0lGODlhAQABAAAAACw=" alt=""> ' + esc(sentence()) + '</p>',
  '<p><svg width="12" height="12" viewBox="0 0 12 12"><path d="M0 0h12v12H0z"/></svg> ' + esc(sentence()) + '</p>',
  '<p><img src="/media/' + word() + '.jpg" style="width: 24px" alt="' + word() + '"> <img src="/media/' + word() + '.jpg" width="640" height="360" alt="' + word() + '"></p>',
  '<p><img src="/media/' + word() + '.png" alt="\\frac{a}{b}" width="20" height="10"></p>',
  '<p>It&#39;s ' + word() + ' &mdash; ' + word() + '&nbsp;' + word() + ' &copy; ' + word() + '</p>',
]);
const preItem = () => pick([
  '<ul><li><a href="/">Home</a></li><li><a href="/' + word() + '/">' + title() + '</a></li><li>' + word() + '</li></ul>',
  '<p>' + int(2, 12) + ' min read</p>',
  '<div>Reading time: ' + int(2, 9) + ' minutes</div>',
  '<p>By ' + title() + '</p>',
  '<span>Posted by ' + title() + '</span>',
  '<div>' + title() + ' · March ' + int(1, 28) + ', 2024</div>',
  '<p>March ' + int(1, 28) + ', 2024</p>',
  '<p><time datetime="2024-03-03">Mar ' + int(1, 28) + ', 2024</time></p>',
  '<div>' + int(2, 9) + ' days ago</div>',
  '<h2>Contents</h2><ul><li><a href="#a">' + word() + '</a></li><li><a href="#b">' + word() + '</a></li><li><a href="#c">' + word() + '</a></li></ul>',
  '<ul><li>' + word() + '</li><li>' + word() + '</li></ul>',
  '<p>Pinned</p>',
  '<div><a href="/posts/">Posts</a></div>',
  '<p>Current time in</p>',
  '<a href="/promo"><div>' + words(4) + '</div></a>',
  '<div><img src="/b/' + word() + '.png" alt=""><a href="/cat/' + word() + '">' + word() + '</a></div>',
]);
const postItem = () => pick([
  '<h2>Related posts</h2><ul><li><a href="/x1">' + title() + '</a></li><li><a href="/x2">' + title() + '</a></li></ul>',
  '<h3>Further reading</h3><ul><li><a href="https://other.example/a">' + title() + '</a></li><li><a href="https://other.example/b">' + title() + '</a></li></ul>',
  '<p>Originally published on ' + title() + '.</p>',
  '<p>Leave a comment</p>',
  '<div><p>Subscribe to our newsletter for ' + words(3) + '</p></div>',
  '<ul><li>Sign up for the newsletter</li><li>' + word() + '</li></ul>',
  '<div><span>Share</span> <a href="/s/' + word() + '">' + word() + '</a></div>',
  '<span>' + int(2, 99) + ' Likes</span>',
  '<div><a href="/tag/' + word() + '">' + word() + '</a> <a href="/tag/' + word() + '">' + word() + '</a></div>',
  '<div><p>Written by</p><p>' + title() + ', ' + word() + '@example.com</p></div>',
  '<p>For more on ' + word() + ', see our guide.</p>',
  '<div><div><img src="/c/' + word() + '.jpg" alt=""><h3>' + title() + '</h3></div><div><img src="/c/' + word() + '.jpg" alt=""><h3>' + title() + '</h3></div></div>',
  '<hr><section><p><a href="/p1">' + title() + '</a></p><p><a href="/p2">' + title() + '</a></p></section>',
  '<h3>Subscribe</h3><p>' + esc(sentence()) + '</p>',
  '<div><p>About the author</p><p>' + esc(sentence()) + '</p></div>',
  '<p>© 2024 ' + title() + '</p>',
  '<audio src="/a/' + word() + '.mp3"></audio><p>Listen to this article</p>',
]);
const blocks0 = (a, b) => (chance(0.5) ? preItem() + '\n' : '') + (chance(0.3) ? preItem() + '\n' : '') + blocks1(a, b) + (chance(0.5) ? '\n' + postItem() : '') + (chance(0.3) ? '\n' + postItem() : '');
const blocks = (a, b) => blocks0(a, b);
const blocks1 = (a, b) => (WIDE ? feature() + '\n' : '') + Array.from({ length: int(a, b) }, () => (chance(0.15) ? clutter() : block())).join('\n');
const nav = () => '<nav' + (chance(0.5) ? ' class="site-nav"' : '') + '><ul>' + Array.from({ length: int(3, 6) }, () => '<li><a href="/' + slug(word()) + '">' + title() + '</a></li>').join('') + '</ul></nav>';
const footer = () => '<footer' + (chance(0.5) ? ' class="site-footer"' : '') + '><p>' + esc(sentence()) + '</p><p><a href="/privacy">Privacy</a> <a href="/terms">Terms</a></p></footer>';
const head = (t, extra) => '<head><meta charset="utf-8"><title>' + esc(t) + '</title>' + (chance(0.6) ? '<meta name="description" content="' + esc(sentence()) + '">' : '') + (chance(0.4) ? '<meta property="og:title" content="' + esc(t) + '">' : '') + (chance(0.3) ? '<link rel="stylesheet" href="/site.css">' : '') + (chance(0.3) ? '<meta property="og:image" content="https://cdn.example.com/cover.jpg?w=1200">' : '') + (chance(0.3) ? '<script>window.x = 1;</script>' : '') + (extra || '') + headExtra() + '</head>';
const page = (h, b) => '<!DOCTYPE html>\n<html lang="en">\n' + h + '\n<body' + (chance(0.3) ? ' class="' + pick(['home', 'post-template', 'page']) + '"' : '') + '>\n' + b + bodyExtra() + '\n</body>\n</html>\n';
const site = () => pick(['Copper Notes', 'Harbor Weekly', 'Ember Docs', 'Quartz Journal']);

const families = {
  blog() {
    const t = title(), s = site();
    const docTitle = chance(0.5) ? t + pick([' | ', ' - ', ' – ']) + s : t;
    const byline = chance(0.4) ? '<p class="byline">By ' + title() + '</p>' : '';
    const date = chance(0.4) ? '<time datetime="2024-0' + int(1, 9) + '-1' + int(0, 9) + '">' + pick(['March', 'June', 'October']) + ' ' + int(1, 28) + ', 2024</time>' : '';
    const ld = chance(0.25) ? '<script type="application/ld+json">{"@context":"https://schema.org","@type":"BlogPosting","headline":"' + t + '"}</script>' : '';
    const body = '<header><a href="/" class="logo">' + s + '</a>' + nav() + '</header>\n<main>\n<article>\n<h1>' + esc(t) + '</h1>\n' + byline + date + '\n' + blocks(3, 18) + '\n</article>\n' + (chance(0.5) ? '<aside class="sidebar"><h3>Related</h3><ul><li><a href="/a">' + title() + '</a></li><li><a href="/b">' + title() + '</a></li></ul></aside>' : '') + '\n</main>\n' + footer();
    return { url: 'https://' + pick(['blog.example.com', 'notes.example.org', 'example.net']) + '/' + pick(['2024/05/', 'posts/', '']) + slug(t), html: page(head(docTitle, ld), body) };
  },
  docs() {
    const t = title(), s = site();
    const side = '<div class="' + pick(['sidebar', 'docs-sidebar', 'toc']) + '"><ul>' + Array.from({ length: int(3, 8) }, () => '<li><a href="/docs/' + slug(word()) + '">' + title() + '</a></li>').join('') + '</ul></div>';
    const body = '<header class="topbar">' + nav() + '</header>\n<div class="layout">' + side + '\n<main' + (chance(0.5) ? ' class="content"' : '') + '>\n' + (chance(0.4) ? '<p class="eyebrow">' + words(3) + '</p>' : '') + '<h1>' + esc(t) + '</h1>\n' + blocks(4, 20) + '\n</main></div>\n' + footer();
    return { url: 'https://docs.example.' + pick(['com', 'org', 'dev']) + '/guide/' + slug(t), html: page(head(t + ' - ' + s), body) };
  },
  news() {
    const t = title(), s = site();
    const crumbs = chance(0.5) ? '<div class="breadcrumbs"><a href="/">Home</a> &gt; <a href="/world">World</a></div>' : '';
    const share = chance(0.5) ? '<div class="share-buttons"><a href="https://social.example/share">Share</a></div>' : '';
    const related = chance(0.5) ? '<section class="related-articles"><h2>More stories</h2><ul><li><a href="/x">' + title() + '</a></li><li><a href="/y">' + title() + '</a></li></ul></section>' : '';
    const news = chance(0.4) ? '<div class="newsletter"><p>Sign up for our newsletter.</p><form><input type="email"><button>Subscribe</button></form></div>' : '';
    const comments = chance(0.3) ? '<div id="comments"><h3>Comments</h3><p>' + esc(sentence()) + '</p></div>' : '';
    const body = '<header>' + nav() + '</header>\n' + crumbs + '\n<div class="article-body">\n<h1>' + esc(t) + '</h1>\n<p class="byline">By ' + title() + '</p>\n' + blocks(5, 20) + '\n' + share + '\n</div>\n' + related + news + comments + '\n' + footer();
    return { url: 'https://news.example.' + pick(['com', 'net']) + '/' + pick(['world', 'tech', 'science']) + '/' + slug(t), html: page(head(t + ' | ' + s), body) };
  },
  github() {
    const owner = word(), repo = word() + '-' + word(), n = int(1, 400), t = title();
    const issue = chance(0.5);
    const body = '<header class="AppHeader">' + nav() + '</header>\n<main>\n' + (issue
      ? '<div class="js-issue-title"><h1 class="gh-header-title"><bdi class="js-issue-title markdown-title">' + esc(t) + '</bdi> <span>#' + n + '</span></h1></div>\n<div class="comment-body markdown-body">' + blocks(2, 10) + '</div>'
      : '<div class="repository-content"><article class="markdown-body entry-content"><h1>' + repo + '</h1>' + blocks(3, 15) + '</article></div>') + '\n</main>\n' + footer();
    const url = chance(0.5) ? 'https://github.com/' + owner + '/' + repo + (issue ? '/issues/' + n : '') : 'https://git.example.com/' + owner + '/' + repo;
    return { url, html: page(head((issue ? t + ' · Issue #' + n + ' · ' : '') + owner + '/' + repo), body) };
  },
  ghx() {
    if (!WIDE) return families.github();
    const owner = word(), repo = word() + '-' + word(), n = int(1, 400), t = title(), pr = chance(0.5);
    const comment = () => '<div class="timeline-comment"><a class="author" href="https://github.com/' + word() + '">' + word() + '</a><relative-time datetime="2024-0' + int(1, 9) + '-1' + int(0, 9) + 'T10:00:00Z">Mar 3</relative-time><div class="comment-body markdown-body">' + blocks1(1, 4) + '</div></div>';
    const icomment = () => '<div data-wrapper-timeline-id="c' + int(1, 999) + '"><div class="react-issue-comment"><a data-testid="avatar-link" href="https://github.com/' + word() + '">' + word() + '</a><relative-time datetime="2024-05-0' + int(1, 9) + 'T08:00:00Z">May</relative-time><div class="markdown-body">' + blocks1(1, 3) + '</div></div></div>';
    const body = '<div class="js-header-wrapper">' + nav() + '</div>\n<main>' + (pr
      ? '<div class="gh-header-title"><h1>' + esc(t) + ' #' + n + '</h1></div><div class="gh-header-meta"><a class="author" href="https://github.com/' + owner + '">' + owner + '</a></div><div class="pull-discussion-timeline"><div id="pullrequest-' + n + '">' + comment() + '</div>' + Array.from({ length: int(0, 3) }, comment).join('') + '</div>'
      : '<h1 data-testid="issue-title">' + esc(t) + ' #' + n + '</h1><div data-testid="issue-metadata-sticky"></div><div data-testid="issue-viewer-issue-container"><a data-testid="issue-body-header-author" href="https://github.com/' + owner + '">' + owner + '</a><relative-time datetime="2024-02-0' + int(1, 9) + 'T09:00:00Z">Feb</relative-time><div data-testid="issue-body-viewer"><div class="markdown-body">' + blocks1(1, 6) + '<div class="highlight highlight-source-js"><pre>let x = ' + n + ';</pre></div><button>Copy</button></div></div></div>' + Array.from({ length: int(0, 3) }, icomment).join('')) + '</main>\n' + footer();
    return { url: 'https://github.com/' + owner + '/' + repo + (pr ? '/pull/' : '/issues/') + n, html: page(head(t + (pr ? ' by ' + owner + ' · Pull Request #' : ' · Issue #') + n + ' · ' + owner + '/' + repo, ghMeta()), body) };
  },
  plain() {
    const t = title();
    return { url: 'https://example.com/' + slug(t), html: page(head(t), (chance(0.4) ? '<div>' + words(2) + '</div>' : '') + '<h1>' + esc(t) + '</h1>\n' + blocks(1, 12)) };
  },
};
const names = Object.keys(families).filter(f => WIDE || f !== 'ghx');
for (let i = 0; i < count; i++) {
  const fam = names[i % names.length];
  const p = families[fam]();
  console.log(JSON.stringify({ name: fam + '-' + seed0 + '-' + i, ...p }));
}

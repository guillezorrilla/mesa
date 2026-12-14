// Figure and image shapes for the page twin: every imageRules path (picture, lazy images, figure and
// p:has([class*=caption]) captions) in random combinations. node gen-fig.mjs SEED COUNT > corpus.jsonl
const [seed, count] = process.argv.slice(2).map(Number);
let s = seed;
const rnd = () => ((s = (s * 1103515245 + 12345) % 2147483648) / 2147483648);
const pick = (a) => a[Math.floor(rnd() * a.length)];
const W = ['river', 'lantern', 'orbit', 'cedar', 'maple', 'copper', 'harbor', 'falcon', 'meadow', 'prism'];
const words = (n) => Array.from({ length: n }, () => pick(W)).join(' ');
const sentence = () => { const t = words(2 + Math.floor(rnd() * 8)); return t[0].toUpperCase() + t.slice(1) + '.'; };
const src = () => pick(['/m/' + pick(W) + '.jpg', 'https://cdn.example.com/' + pick(W) + '.png', '/img/' + pick(W), '/m/' + pick(W) + '.jpg?w=1200', 'data:image/gif;base64,R0lGODlhAQABAAAAACw=', 'data:image/svg+xml,%3Csvg%3E', '']);
const alt = () => pick(['', pick(W), sentence(), 'IMG_2024.jpg', '2024-05-01', '12345', 'https://x.example/a']);
const srcset = () => pick(['/m/a.jpg 480w, /m/b.jpg 960w', '/m/a.jpg 1x, /m/b.jpg 2x', '/m/q.jpg', 'https://cdn.example.com/a.webp 800w']);
const img = () => {
  const a = [];
  const s1 = src(); if (s1 || rnd() < 0.5) a.push('src="' + s1 + '"');
  if (rnd() < 0.6) a.push('alt="' + alt() + '"');
  if (rnd() < 0.2) a.push('data-src="/m/lazy-' + pick(W) + '.jpg"');
  if (rnd() < 0.15) a.push('data-srcset="' + srcset() + '"');
  if (rnd() < 0.15) a.push('srcset="' + srcset() + '"');
  if (rnd() < 0.15) a.push('class="' + pick(['lazy', 'lazyload', 'lazy lazyload']) + '"');
  if (rnd() < 0.1) a.push('loading="lazy"');
  if (rnd() < 0.1) a.push('title="' + sentence() + '"');
  if (rnd() < 0.1) a.push('width="' + (100 + Math.floor(rnd() * 900)) + '"');
  return '<img ' + a.join(' ') + '>';
};
const picture = () => '<picture>' + Array.from({ length: Math.floor(rnd() * 3) }, () => '<source srcset="' + srcset() + '"' + (rnd() < 0.4 ? ' media="(min-width: 600px)"' : '') + (rnd() < 0.3 ? ' type="image/webp"' : '') + '>').join('') + (rnd() < 0.85 ? img() : '') + '</picture>';
const media = () => pick([img, img, picture, () => '<a href="/m/big-' + pick(W) + '.jpg">' + img() + '</a>', () => '<div class="img-wrap">' + img() + '</div>', () => img() + img()])();
const caption = () => pick([
  '', '<figcaption>' + sentence() + '</figcaption>', '<figcaption><p>' + sentence() + '</p></figcaption>',
  '<figcaption>' + sentence() + ' <a href="/credit">' + pick(W) + '</a></figcaption>', '<figcaption><em>' + sentence() + '</em> ' + sentence() + '</figcaption>',
  '<p class="caption">' + sentence() + '</p>', '<div class="caption">' + words(2) + '</div>', '<figcaption></figcaption>', '<figcaption>' + sentence() + ' ' + sentence() + '</figcaption>',
]);
const block = () => pick([
  () => '<figure>' + media() + caption() + '</figure>',
  () => '<figure>' + caption() + media() + '</figure>',
  () => '<p>' + media() + '</p>',
  () => '<p>' + sentence() + ' ' + img() + ' ' + sentence() + '</p>',
  () => '<p>' + img() + '<span class="caption">' + sentence() + '</span></p>',
  () => picture(),
  () => '<figure><blockquote><p>' + sentence() + '</p></blockquote>' + caption() + '</figure>',
  () => '<div class="wp-caption">' + img() + '<p class="wp-caption-text">' + sentence() + '</p></div>',
])();
const para = () => '<p>' + Array.from({ length: 3 + Math.floor(rnd() * 5) }, sentence).join(' ') + '</p>';
for (let i = 0; i < count; i++) {
  const title = sentence().slice(0, -1);
  const body = Array.from({ length: 3 + Math.floor(rnd() * 5) }, () => (rnd() < 0.5 ? block() : para())).join('\n');
  const html = '<!DOCTYPE html><html><head><title>' + title + '</title></head><body><article><h1>' + title + '</h1>' + para() + para() + para() + body + para() + '</article></body></html>';
  console.log(JSON.stringify({ name: 'fig-' + seed + '-' + i, url: 'https://notes.example.org/a/' + i, html }));
}

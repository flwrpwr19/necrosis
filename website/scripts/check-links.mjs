// Checks the links between the pages in dist/: files, fragments, images,
// scripts, and styles, also inside srcdoc frames and style sheets. Links to
// other sites are left alone. Set NECROSIS_SITE_BASE to the value that the
// build used.
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const dist = fileURLToPath(new URL('../dist/', import.meta.url));
const base = `/${(process.env.NECROSIS_SITE_BASE ?? '').replace(/^\/|\/$/g, '')}/`.replace('//', '/');
const entries = readdirSync(dist, { recursive: true });
const pages = entries.filter((file) => file.endsWith('.html'));
const sheets = entries.filter((file) => file.endsWith('.css'));
const address = (file) => new URL(base + file.split(sep).join('/'), 'http://site.invalid');
const decode = (value) => value.replaceAll('&quot;', '"').replaceAll('&#34;', '"').replaceAll('&#39;', "'")
  .replaceAll('&lt;', '<').replaceAll('&gt;', '>').replaceAll('&#38;', '&').replaceAll('&amp;', '&');
const problems = [];
let checked = 0;

/** The tags of a page, as names with attributes, and the text of its styles. */
function read(html) {
  const tags = [];
  const styles = [];
  // Read in order, because the srcdoc of a frame contains tags of its own.
  const token = /<!--[^]*?-->|<([a-z][^\s>/]*)((?:"[^"]*"|'[^']*'|[^'">])*)>/gi;
  for (let match; (match = token.exec(html));) {
    if (!match[1]) continue;
    const name = match[1].toLowerCase();
    const attributes = {};
    for (const [, key, double, single] of match[2].matchAll(/([^\s"'=<>/]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g)) {
      attributes[key.toLowerCase()] = decode(double ?? single);
    }
    if (attributes.style) styles.push(attributes.style);
    tags.push({ name, attributes });
    if (name === 'script' || name === 'style') {
      const end = html.indexOf(`</${name}`, token.lastIndex);
      if (name === 'style') styles.push(html.slice(token.lastIndex, end));
      token.lastIndex = end;
    }
  }
  return { tags, styles };
}

const anchors = new Map();
function hasAnchor(file, id) {
  if (!anchors.has(file)) {
    const { tags } = read(readFileSync(file, 'utf8'));
    anchors.set(file, new Set(tags.flatMap(({ name, attributes }) => name === 'a' ? [attributes.id, attributes.name] : [attributes.id])));
  }
  return anchors.get(file).has(id);
}

const cssLinks = (css) => [...css.replace(/\/\*[^]*?\*\//g, '').matchAll(/url\(\s*(?:"([^"]*)"|'([^']*)'|([^\s"')]+))\s*\)/g)].map((match) => match[1] ?? match[2] ?? match[3]);
// A candidate ends at a comma with a space, so that data: addresses stay whole.
const srcsetLinks = (value) => value.trim().split(/,\s+/).map((candidate) => candidate.trim().split(/\s+/)[0]);

function check(where, value, root) {
  const link = new URL(value, root);
  if (link.origin !== root.origin) return;
  checked += 1;
  const path = decodeURIComponent(link.pathname);
  let target = path.startsWith(base) ? join(dist, path.slice(base.length)) : '';
  if (target && existsSync(target) && statSync(target).isDirectory()) target = join(target, 'index.html');
  if (!target || !existsSync(target)) problems.push(`${where}: ${value} has no file`);
  else if (link.hash && target.endsWith('.html') && !hasAnchor(target, decodeURIComponent(link.hash.slice(1)))) {
    problems.push(`${where}: ${value} has no such anchor in ${relative(dist, target)}`);
  }
}

function checkPage(where, html, here) {
  const { tags, styles } = read(html);
  const root = new URL(tags.find(({ name }) => name === 'base')?.attributes.href ?? '', here);
  for (const { name, attributes } of tags) {
    if (name === 'base') continue;
    const { href, src, poster, srcset, imagesrcset, srcdoc } = attributes;
    for (const value of [href, src, poster]) if (value !== undefined) check(where, value, root);
    for (const value of [srcset, imagesrcset]) if (value) srcsetLinks(value).forEach((link) => check(where, link, root));
    // A page inside srcdoc starts its relative links at the page that shows it.
    if (srcdoc) checkPage(`${where}, in the frame "${attributes.title ?? ''}"`, srcdoc, root);
  }
  for (const link of styles.flatMap(cssLinks)) check(where, link, root);
}

for (const file of pages) checkPage(file, readFileSync(join(dist, file), 'utf8'), address(file));
for (const file of sheets) {
  for (const link of cssLinks(readFileSync(join(dist, file), 'utf8'))) check(file, link, address(file));
}

if (problems.length) {
  console.error(problems.join('\n'));
  process.exit(1);
}
console.log(`${checked} links in ${pages.length} pages and ${sheets.length} style sheets resolve.`);

// Checks the links between the pages in dist/: files, fragments, images,
// scripts, and styles. Links to other sites are left alone. Set
// NECROSIS_SITE_BASE to the value that the build used.
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const dist = fileURLToPath(new URL('../dist/', import.meta.url));
const base = `/${(process.env.NECROSIS_SITE_BASE ?? '').replace(/^\/|\/$/g, '')}/`.replace('//', '/');
const files = readdirSync(dist, { recursive: true }).filter((file) => file.endsWith('.html'));
const text = new Map();
const load = (file) => {
  if (!text.has(file)) text.set(file, readFileSync(file, 'utf8'));
  return text.get(file);
};
const decode = (value) => value.replaceAll('&amp;', '&').replaceAll('&#39;', "'").replaceAll('&quot;', '"');
const problems = [];
let checked = 0;

for (const file of files) {
  // A page inside srcdoc has its own addresses, and its source page is checked too.
  const page = load(join(dist, file)).replace(/\ssrcdoc="[^"]*"/g, '').replace(/<script\b[^>]*>[^]*?<\/script>/g, (tag) => tag.slice(0, tag.indexOf('>') + 1));
  const here = new URL(base + file.split(sep).join('/'), 'http://site.invalid');
  const root = new URL(/<base href="([^"]+)"/.exec(page)?.[1] ?? '', here);
  for (const [, , value] of page.replace(/<base\b[^>]*>/, '').matchAll(/\s(?:href|src)=(["'])(.*?)\1/g)) {
    const link = new URL(decode(value), root);
    if (link.origin !== here.origin) continue;
    checked += 1;
    const path = decodeURIComponent(link.pathname);
    let target = path.startsWith(base) ? join(dist, path.slice(base.length)) : '';
    if (target && existsSync(target) && statSync(target).isDirectory()) target = join(target, 'index.html');
    if (!target || !existsSync(target)) problems.push(`${file}: ${value} has no file`);
    else if (link.hash && target.endsWith('.html')) {
      const id = decodeURIComponent(link.hash.slice(1));
      const found = [...load(target).matchAll(/\s(?:id|name)=(["'])(.*?)\1/g)].some((match) => decode(match[2]) === id);
      if (!found) problems.push(`${file}: ${value} has no such heading in ${relative(dist, target)}`);
    }
  }
}

if (problems.length) {
  console.error(problems.join('\n'));
  process.exit(1);
}
console.log(`${checked} links in ${files.length} pages resolve.`);

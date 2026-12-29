import { execFileSync } from 'node:child_process';
import { cpSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { figureBuilder } from './book-figures.mjs';

const repo = fileURLToPath(new URL('../../', import.meta.url));
const site = join(repo, 'website');
const book = join(site, 'src/book');
const target = join(site, 'target/public/book');
const scratch = realpathSync(mkdtempSync(join(tmpdir(), 'necrosis-book-')));
const json = (file) => JSON.parse(readFileSync(join(book, file), 'utf8'));

try {
  execFileSync('cargo', ['build', '--locked', '-p', 'necrosis_driver'], { cwd: repo, stdio: 'inherit' });
  const metadata = JSON.parse(execFileSync('cargo', ['metadata', '--locked', '--no-deps', '--format-version', '1'], { cwd: repo }));
  const cli = join(metadata.target_directory, 'debug/necrosis');
  const run = (...args) => execFileSync(cli, args, { cwd: scratch, stdio: 'inherit' });
  mkdirSync(target, { recursive: true });

  run('fmt', '--check', join(book, 'samples'));
  run('fmt', '--check', join(book, 'chapters'));
  run('doc', 'std');
  publishReference(join(scratch, 'target/doc'), join(target, 'std'));

  const showcase = join(scratch, 'showcase');
  mkdirSync(showcase);
  cpSync(join(repo, 'showcase', 'Necrosis.toml'), join(showcase, 'Necrosis.toml'));
  cpSync(join(repo, 'showcase', 'src'), join(showcase, 'src'), { recursive: true });
  run('build', '--web', showcase);
  const publicShowcase = join(site, 'target/public/showcase');
  mkdirSync(publicShowcase, { recursive: true });
  cpSync(join(showcase, 'target/web/index.html'), join(publicShowcase, 'app.html'));
  run('build', '--web', '--surface', 'ShowcaseHome', showcase);
  cpSync(join(showcase, 'target/web/index.html'), join(publicShowcase, 'index.html'));
  run('doc', showcase);
  publishReference(join(showcase, 'target/doc'), join(publicShowcase, 'reference'), '../../');

  const figures = figureBuilder({
    cli, scratch, pages: target,
    samples: join(book, 'samples'),
    examples: join(site, 'src/examples'),
    sessions: json('sessions.json'),
  });
  const parts = json('contents.json').map((part) => ({
    title: part.title,
    chapters: part.chapters.map((slug) => ({ slug, ...chapter(slug, run, figures) })),
  }));
  const slugs = parts.flatMap((part) => part.chapters.map(({ slug }) => slug));
  const stray = readdirSync(join(book, 'chapters')).filter((file) => !slugs.includes(file.replace(/\.nc$/, '')));
  if (stray.length) throw new Error(`Chapters missing from contents.json: ${stray.join(', ')}`);
  if (figures.unused().length) throw new Error(`Samples that no chapter uses: ${figures.unused().join(', ')}`);
  if (figures.unplayed().length) throw new Error(`Sessions that no chapter uses: ${figures.unplayed().join(', ')}`);
  checkLibrary(parts.flatMap((part) => part.chapters).find(({ slug }) => slug === 'library'));
  writeFileSync(join(site, 'target/book.json'), JSON.stringify(parts));
} finally {
  rmSync(scratch, { recursive: true, force: true });
}

/** Compiles one chapter and puts its samples where the links to them stand. */
function chapter(slug, run, figures) {
  cpSync(join(book, 'chapters', `${slug}.nc`), join(scratch, `${slug}.nc`));
  run('build', '--web', '--surface', 'Chapter', `${slug}.nc`);
  const page = readFileSync(join(scratch, 'target/web/index.html'), 'utf8');
  const body = /<main>\s*([^]*?)\s*<\/main>/.exec(page)?.[1];
  // These static fragments inherit the book's styles. Put interactive or
  // styled surfaces in an iframe with their own generated page and runtime.
  if (!body || / class=| data-nc-|<script\b/.test(body)) {
    throw new Error(`Book chapter ${slug} must compile to unstyled static markup`);
  }
  // The chapter opens with the page title, which PageHead displays, and an introduction.
  const opening = /^\s*<h1>([^<]+)<\/h1>\s*<p>([^<]+)<\/p>([^]*)$/.exec(body);
  if (!opening) throw new Error(`Chapter ${slug} must open with a title and a paragraph`);
  const [, title, summary, rest] = opening;
  const ids = new Set();
  const markup = rest
    .replace(/`([^`<]+)`/g, '<code>$1</code>')
    .replace(/<(h[23])>([^]*?)<\/\1>/g, (_, level, text) => {
      const id = text.replace(/<[^>]+>|&\w+;/g, '').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
      if (ids.has(id)) throw new Error(`Chapter ${slug} has two headings called ${id}`);
      ids.add(id);
      return `<${level} id="${id}">${text}</${level}>`;
    });
  if (markup.includes('`')) throw new Error(`Chapter ${slug} has an unpaired backtick`);
  const segments = markup.split(/<a href="#([^"]+)">([^<]+)<\/a>/);
  const content = [];
  for (let i = 0; i < segments.length; i += 3) {
    if (segments[i].trim()) content.push({ html: segments[i] });
    if (i + 1 < segments.length) content.push({ figure: figures.build(segments[i + 1], segments[i + 2]) });
  }
  return { title, summary, content };
}

/** Every item that a bundled tome exposes needs a line in the library chapter. */
function checkLibrary({ content }) {
  const markup = content.map(({ html = '' }) => html).join('');
  const sections = new Map(markup.split('<h2 ').slice(1).map((section) => [/<code>([^<]+)<\/code>/.exec(section)?.[1], section]));
  const stdlib = join(repo, 'crates/necrosis_driver/stdlib');
  for (const file of readdirSync(stdlib)) {
    const tome = file === 'anatomy.nc' ? 'std::ui::anatomy' : `std::${file.replace(/\.nc$/, '')}`;
    const section = sections.get(tome);
    if (!section) throw new Error(`The library chapter has no section for ${tome}`);
    for (const [, path] of readFileSync(join(stdlib, file), 'utf8').matchAll(/^expose \w+ ([\w.:]+)/gm)) {
      const name = path.split('::').at(-1).replace(/:$/, '');
      if (!section.includes(`<code>${name}<`) && !section.includes(`<code>${name}(`) && !section.includes(`<code>${name}[`)) {
        throw new Error(`The library chapter does not describe ${tome}::${name}`);
      }
    }
  }
}

/** `root` is where the links in the surface previews start, seen from the pages. */
function publishReference(docs, destination, root) {
  const staged = mkdtempSync(`${destination}-`);
  try {
    // Pathology publishes each local rebuild in a fresh generation. Export
    // those assets at a stable URL so directory names survive site rebuilds.
    const index = readFileSync(join(docs, 'index.html'), 'utf8');
    const marker = /^<!--necrosis-doc (pages-[a-zA-Z0-9]{6})-->/.exec(index);
    if (!marker) throw new Error('Missing published documentation generation');
    cpSync(join(docs, marker[1]), join(staged, 'pages'), { recursive: true });
    for (const file of root ? readdirSync(join(staged, 'pages')) : []) {
      if (!file.startsWith('preview-')) continue;
      const preview = join(staged, 'pages', file);
      writeFileSync(preview, readFileSync(preview, 'utf8').replace('<head>', `<head><base href="${root}">`));
    }
    const publicIndex = index.slice(marker[0].length).replaceAll(`href='${marker[1]}/`, "href='pages/");
    writeFileSync(join(staged, 'index.html'), publicIndex);
    rmSync(destination, { recursive: true, force: true });
    renameSync(staged, destination);
  } finally {
    rmSync(staged, { recursive: true, force: true });
  }
}

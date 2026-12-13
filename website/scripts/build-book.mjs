import { execFileSync } from 'node:child_process';
import { cpSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const repo = fileURLToPath(new URL('../../', import.meta.url));
const site = join(repo, 'website');
const target = join(site, 'target/public/book');
const scratch = mkdtempSync(join(tmpdir(), 'necrosis-book-'));

try {
  execFileSync('cargo', ['build', '--locked', '-p', 'necrosis_driver'], { cwd: repo, stdio: 'inherit' });
  const metadata = JSON.parse(execFileSync('cargo', ['metadata', '--locked', '--no-deps', '--format-version', '1'], { cwd: repo }));
  const cli = join(metadata.target_directory, 'debug/necrosis');
  const run = (...args) => execFileSync(cli, args, { cwd: scratch, stdio: 'inherit' });
  for (const name of ['book-counter.nc', 'book-capacity.nc', 'book-cultures.nc', 'book-chapters.nc']) {
    cpSync(join(site, 'src/examples', name), join(scratch, name));
  }
  run('test', 'book-cultures.nc');
  run('doc', 'std');
  mkdirSync(target, { recursive: true });
  for (const name of ['counter', 'capacity']) {
    run('build', '--web', `book-${name}.nc`);
    cpSync(join(scratch, 'target/web/index.html'), join(target, `${name}.html`));
  }
  const chapters = {};
  for (const chapter of ['Borrow', 'Counter', 'Capacity', 'Reference']) {
    run('build', '--web', '--surface', chapter, 'book-chapters.nc');
    const page = readFileSync(join(scratch, 'target/web/index.html'), 'utf8');
    const body = /<main>\s*([^]*?)\s*<\/main>/.exec(page)?.[1];
    // These static fragments inherit the book's styles. Put interactive or
    // styled surfaces in an iframe with their own generated page and runtime.
    if (!body || / class=| data-nc-|<script\b/.test(body)) {
      throw new Error(`Book chapter ${chapter} must compile to unstyled static markup`);
    }
    chapters[chapter] = body;
  }
  writeFileSync(join(site, 'target/book-chapters.json'), JSON.stringify(chapters));
  const staged = mkdtempSync(join(target, 'reference-'));
  try {
    // Pathology publishes each local rebuild in a fresh generation. Export
    // those assets at a stable URL so directory names survive site rebuilds.
    const docs = join(scratch, 'target/doc');
    const index = readFileSync(join(docs, 'index.html'), 'utf8');
    const marker = /^<!--necrosis-doc (pages-[a-zA-Z0-9]{6})-->/.exec(index);
    if (!marker) throw new Error('Missing published documentation generation');
    cpSync(join(docs, marker[1]), join(staged, 'pages'), { recursive: true });
    const publicIndex = index.slice(marker[0].length).replaceAll(`href='${marker[1]}/`, "href='pages/");
    writeFileSync(join(staged, 'index.html'), publicIndex);
    rmSync(join(target, 'std'), { recursive: true, force: true });
    renameSync(staged, join(target, 'std'));
  } finally {
    rmSync(staged, { recursive: true, force: true });
  }
} finally {
  rmSync(scratch, { recursive: true, force: true });
}

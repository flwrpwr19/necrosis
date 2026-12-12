import { execFileSync } from 'node:child_process';
import { cpSync, mkdirSync, mkdtempSync, renameSync, rmSync } from 'node:fs';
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
  for (const name of ['book-counter.nc', 'book-cultures.nc']) {
    cpSync(join(site, 'src/examples', name), join(scratch, name));
  }
  run('test', 'book-cultures.nc');
  run('build', '--web', 'book-counter.nc');
  run('doc', 'std');
  mkdirSync(target, { recursive: true });
  cpSync(join(scratch, 'target/web/index.html'), join(target, 'counter.html'));
  const staged = mkdtempSync(join(target, 'reference-'));
  try {
    cpSync(join(scratch, 'target/doc'), staged, { recursive: true });
    rmSync(join(target, 'std'), { recursive: true, force: true });
    renameSync(staged, join(target, 'std'));
  } finally {
    rmSync(staged, { recursive: true, force: true });
  }
} finally {
  rmSync(scratch, { recursive: true, force: true });
}

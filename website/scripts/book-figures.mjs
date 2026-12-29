// Runs the book's samples. A chapter names a sample with a link such as
// `Link("values.nc", href: "#run-values")`. The part before the first dash
// says what to do with it, and the rest names a file, a session, or a page.
import { execFileSync, spawnSync } from 'node:child_process';
import { closeSync, cpSync, existsSync, mkdirSync, openSync, readFileSync } from 'node:fs';
import { delimiter, dirname, join } from 'node:path';

export function figureBuilder({ cli, samples, examples, scratch, pages, sessions }) {
  const files = join(scratch, 'samples');
  cpSync(samples, files, { recursive: true });
  for (const name of ['counter', 'capacity']) cpSync(join(examples, `book-${name}.nc`), join(files, `book-${name}.nc`));
  const env = {
    ...process.env,
    PATH: dirname(cli) + delimiter + process.env.PATH,
    NO_COLOR: '1',
    // Fixed so that the commit named in the packages chapter is the same in every build.
    GIT_AUTHOR_NAME: 'Necrosis book', GIT_AUTHOR_EMAIL: 'book@example.invalid', GIT_AUTHOR_DATE: '2026-01-01T00:00:00Z',
    GIT_COMMITTER_NAME: 'Necrosis book', GIT_COMMITTER_EMAIL: 'book@example.invalid', GIT_COMMITTER_DATE: '2026-01-01T00:00:00Z',
    GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1',
  };
  const used = new Set();
  const helps = new Map();
  const built = new Map();

  function execute(command, args, { cwd = files, fails = false, input = '' } = {}) {
    // Both streams go to one file, so that their lines keep the order of a terminal.
    const log = join(scratch, 'output.txt');
    const stream = openSync(log, 'w');
    const result = spawnSync(command, args, { cwd, env, input, stdio: ['pipe', stream, stream] });
    closeSync(stream);
    if (result.error) throw result.error;
    const output = readFileSync(log, 'utf8').trimEnd();
    const shown = [command === cli ? 'necrosis' : command, ...args].join(' ');
    if ((result.status !== 0) !== fails) {
      throw new Error(`${fails ? 'Expected a failure, but this now works. Update the chapter that shows it' : 'Command failed'}: ${shown}\n${output}`);
    }
    if (output.includes(scratch)) throw new Error(`The output of \`${shown}\` names a temporary folder:\n${output}`);
    return output;
  }
  const necrosis = (args, options) => execute(cli, args, options);
  const read = (file) => {
    used.add(file);
    return readFileSync(join(files, file), 'utf8');
  };

  function web(name) {
    const file = `${name}.nc`;
    necrosis(['autopsy', '--strict', file]);
    necrosis(['build', '--web', file]);
    const program = name.replace(/^book-/, '');
    cpSync(join(files, 'target/web/index.html'), join(pages, `${program}.html`));
    return program;
  }

  function session(name) {
    const steps = sessions[name];
    if (!steps) throw new Error(`Unknown session ${name}`);
    let cwd = join(scratch, 'sessions', name);
    mkdirSync(cwd, { recursive: true });
    const shown = [];
    for (const step of steps) {
      if (step.copy) {
        used.add(step.copy);
        cpSync(join(files, step.copy), join(cwd, step.copy), { recursive: true });
        continue;
      }
      let output = '';
      const folder = /^cd (\S+)$/.exec(step.run);
      if (folder) {
        cwd = join(cwd, folder[1]);
        if (!existsSync(cwd)) throw new Error(`Session ${name}: no folder ${folder[1]}`);
      } else {
        output = execute('sh', ['-c', step.run], { cwd, fails: step.fails });
      }
      if (!step.hidden) shown.push({ command: step.run, output });
    }
    return shown;
  }

  // These commands open windows, wait for edits, or need another machine, so
  // the build only checks that the compiler still knows them and their flags.
  function commands(name) {
    const lines = sessions[name];
    if (!lines) throw new Error(`Unknown commands ${name}`);
    for (const line of lines) {
      const call = /\bnecrosis ([^#]*)/.exec(line);
      if (!call) continue;
      const words = call[1].split(' -- ')[0].trim().split(/\s+/);
      const command = words[0] === 'debride' || (words[0] === 'cache' && /^[a-z]/.test(words[1] ?? '')) ? words.slice(0, 2) : words.slice(0, 1);
      const key = command.join(' ');
      if (!helps.has(key)) helps.set(key, necrosis([...command, '--help']));
      for (const flag of words.filter((word) => word.startsWith('--'))) {
        if (!new RegExp(`${flag}\\b`).test(helps.get(key))) throw new Error(`necrosis ${key} has no ${flag}: ${line}`);
      }
    }
    return lines.map((command) => ({ command, output: '' }));
  }

  const kinds = {
    run: (name) => ({ source: read(`${name}.nc`), command: `necrosis run ${name}.nc`, output: necrosis(['run', `${name}.nc`]) }),
    fails: (name) => ({ source: read(`${name}.nc`), command: `necrosis run ${name}.nc`, output: necrosis(['run', `${name}.nc`], { fails: true }) }),
    refused: (name) => {
      const file = `refused/${name}.nc`;
      const [head, reason] = necrosis(['run', file], { fails: true }).split('\n');
      const code = /E\d+/.exec(head);
      if (!code) throw new Error(`${file} did not fail with a lesion: ${head}`);
      return { source: read(file), output: `${code[0]}: ${reason.trim()}` };
    },
    lint: (name) => ({ source: read(`${name}.nc`), command: `necrosis autopsy ${name}.nc`, output: necrosis(['autopsy', `${name}.nc`]) }),
    web: (name) => ({ source: read(`${name}.nc`), program: web(name) }),
    // A file of a project. The sessions check the project itself.
    file: (path) => ({ source: read(path) }),
    session: (name) => ({ steps: session(name) }),
    commands: (name) => ({ steps: commands(name) }),
  };

  return {
    build(target, title) {
      const [, kind, name] = /^([a-z]+)-(.+)$/.exec(target) ?? [];
      if (!kinds[kind]) throw new Error(`Unknown sample #${target}`);
      if (!built.has(target)) built.set(target, { kind, ...kinds[kind](name) });
      return { title, ...built.get(target) };
    },
    /** Files that no chapter shows and no session runs. */
    unused() {
      const listed = execFileSync('find', ['.', '-type', 'f'], { cwd: samples, encoding: 'utf8' }).trim().split('\n').map((file) => file.slice(2));
      return listed.filter((file) => !used.has(file) && !used.has(file.split('/')[0]));
    },
  };
}

// Runs the book's samples. A chapter names a sample with a link such as
// `Link("values.nc", href: "#run-values")`. The part before the first dash
// says what to do with it, and the rest names a file, a session, or a page.
// What a sample must do stands beside it, in NAME.expected.json.
import { execFileSync, spawnSync } from 'node:child_process';
import { closeSync, cpSync, existsSync, mkdirSync, openSync, readFileSync } from 'node:fs';
import { isDeepStrictEqual } from 'node:util';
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
  const played = new Set();
  const helps = new Map();
  const built = new Map();

  // A terminal shows the lines of both streams as they are written. necrosis
  // writes its own reports line by line, so one file for both (`merged`) keeps
  // that order. A program that it starts holds back its output when that goes to
  // a file, so its errors would come first. Those streams stay apart.
  function execute(command, args, { cwd = files, status = 0, merged = false } = {}) {
    const logs = ['stdout.txt', 'stderr.txt'].map((name) => join(scratch, name));
    const out = openSync(logs[0], 'w');
    const err = openSync(logs[1], 'w');
    const result = spawnSync(command, args, { cwd, env, input: '', stdio: ['pipe', out, merged ? out : err] });
    closeSync(out);
    closeSync(err);
    if (result.error) throw result.error;
    const [output, errors] = logs.map((log) => readFileSync(log, 'utf8').replace(/\n$/, ''));
    const shown = [command === cli ? 'necrosis' : command, ...args].join(' ');
    if (result.status !== status) {
      const problem = status && !result.status ? 'Expected a failure, but this now works. Update the chapter that shows it' : `Expected exit status ${status}, got ${result.status}`;
      throw new Error(`${problem}: ${shown}\n${output}\n${errors}`);
    }
    if ((output + errors).includes(scratch)) throw new Error(`The output of \`${shown}\` names a temporary folder:\n${output}\n${errors}`);
    return { output, errors };
  }
  const necrosis = (args, options) => execute(cli, args, options);
  const read = (file) => {
    used.add(file);
    return readFileSync(join(files, file), 'utf8');
  };
  const lines = (text) => text ? text.split('\n') : [];
  const expected = (name) => {
    if (!existsSync(join(files, `${name}.expected.json`))) throw new Error(`${name}.nc needs a ${name}.expected.json beside it`);
    return JSON.parse(read(`${name}.expected.json`));
  };
  function compare(name, actual, wanted) {
    if (isDeepStrictEqual(actual, wanted)) return;
    throw new Error(`${name}.nc does not do what ${name}.expected.json says. Correct the sample or the expectation, and read the chapter again.\nExpected ${JSON.stringify(wanted, null, 2)}\nGot ${JSON.stringify(actual, null, 2)}`);
  }

  /** Runs a program and compares both streams and the exit status. */
  function program(name, fails) {
    const wanted = expected(name);
    const status = wanted.status ?? 0;
    if ((status !== 0) !== fails) throw new Error(`${name}.expected.json has exit status ${status}, which does not fit its link`);
    const { output, errors } = necrosis(['run', `${name}.nc`], { status });
    compare(name, { ...(status && { status }), stdout: lines(output), ...(errors && { stderr: lines(errors) }) }, wanted);
    return { source: read(`${name}.nc`), command: `necrosis run ${name}.nc`, output, errors };
  }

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
    played.add(name);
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
      let errors = '';
      const folder = /^cd (\S+)$/.exec(step.run);
      if (folder) {
        cwd = join(cwd, folder[1]);
        if (!existsSync(cwd)) throw new Error(`Session ${name}: no folder ${folder[1]}`);
      } else {
        ({ output, errors } = execute('sh', ['-c', step.run], { cwd, status: step.status, merged: !step.run.includes('necrosis run') }));
        if (step.status && !step.says) throw new Error(`Session ${name}: say what \`${step.run}\` reports when it fails`);
        if (step.says && !`${output}\n${errors}`.includes(step.says)) {
          throw new Error(`Session ${name}: \`${step.run}\` does not report "${step.says}":\n${output}\n${errors}`);
        }
      }
      if (!step.hidden) shown.push({ command: step.run, output, errors });
    }
    return shown;
  }

  // These commands open windows, wait for edits, or need another machine, so
  // the build only checks that the compiler still knows them and their flags.
  function commands(name) {
    const calls = sessions[name];
    if (!calls) throw new Error(`Unknown commands ${name}`);
    played.add(name);
    for (const line of calls) {
      const call = /\bnecrosis ([^#]*)/.exec(line);
      if (!call) continue;
      const words = call[1].split(' -- ')[0].trim().split(/\s+/);
      const command = words[0] === 'debride' || (words[0] === 'cache' && /^[a-z]/.test(words[1] ?? '')) ? words.slice(0, 2) : words.slice(0, 1);
      const key = command.join(' ');
      if (!helps.has(key)) helps.set(key, necrosis([...command, '--help']).output);
      for (const flag of words.filter((word) => word.startsWith('--'))) {
        if (!new RegExp(`(?<![\\w-])${flag}(?![\\w-])`).test(helps.get(key))) throw new Error(`necrosis ${key} has no ${flag}: ${line}`);
      }
    }
    return calls.map((command) => ({ command, output: '' }));
  }

  const kinds = {
    run: (name) => program(name, false),
    fails: (name) => program(name, true),
    refused: (name) => {
      const file = `refused/${name}.nc`;
      const [head, reason = ''] = necrosis(['run', file], { status: 1, merged: true }).output.split('\n');
      const lesion = /^ERROR \[lesion: .*\b(E\d+)\]$/.exec(head)?.[1];
      compare(`refused/${name}`, { lesion }, expected(`refused/${name}`));
      return { source: read(file), output: `${lesion}: ${reason.trim()}` };
    },
    lint: (name) => {
      const { output } = necrosis(['autopsy', `${name}.nc`], { merged: true });
      const warnings = [...output.matchAll(/^Warning \[lesion: .*\b(W\d+)\]$/gm)].map(([, code]) => code);
      compare(name, { warnings }, expected(name));
      return { source: read(`${name}.nc`), command: `necrosis autopsy ${name}.nc`, output };
    },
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
    /** Sessions that no chapter shows. */
    unplayed: () => Object.keys(sessions).filter((name) => !played.has(name)),
    /** Files that no chapter shows, no session runs, and no sample is compared with. */
    unused() {
      const listed = execFileSync('find', ['.', '-type', 'f'], { cwd: samples, encoding: 'utf8' }).trim().split('\n').map((file) => file.slice(2));
      return listed.filter((file) => !used.has(file) && !used.has(file.split('/')[0]));
    },
  };
}

import roadmap from '../../../necrosis-plan-v0.1.md?raw';

function rows(heading: string, columns: number) {
  const sectionStart = roadmap.indexOf(`## ${heading}\n`);
  if (sectionStart === -1) throw new Error(`Missing roadmap section: ${heading}`);
  const section = roadmap.slice(sectionStart + 3).split(/^## /m, 1)[0];
  const table = section.split('\n').filter((line) => line.startsWith('|'));
  const data = table.slice(2).map((line) =>
    line.slice(1, -1).split('|').map((cell) => cell.trim().replace(/[`*]/g, '')),
  );
  if (!data.length || data.some((row) => row.length !== columns)) {
    throw new Error(`Unexpected roadmap table: ${heading}`);
  }
  return data;
}

export const releases = rows('Release milestones', 3);
export const latestRelease = releases.filter(([, status]) => status === 'Released').at(-1)?.[2].split(' · ')[0];
export const retirement = rows('Phase 8 — Self-hosting and Rust retirement', 3);
export const currentPhase = releases.find(([, status]) => status === 'In progress')?.[0].split(' · ')[0];


export interface PhaseTask {
  complete: boolean;
  title: string;
  description: string;
  updates: string[];
}

function plainMarkdown(value: string) {
  return value.replace(/\[([^\]]+)\]\([^)]+\)/g, '$1').replace(/\x60|\*\*/g, '').trim();
}

const checklists = new Map<string, PhaseTask[]>();
for (const section of roadmap.split(/^## /m).slice(1)) {
  const phase = /^Phase (\d+) — /.exec(section)?.[1];
  if (!phase) continue;
  const tasks: PhaseTask[] = [];
  for (const [, status, title, description, updates] of section.matchAll(
    /^- \[([ x])\] \*\*(\d+\.\d+ .+?)\*\*[ \t]*(.*)((?:\n  - [^\n]*)*)/gm,
  )) {
    tasks.push({
      complete: status === 'x',
      title: plainMarkdown(title).replace(/\.$/, ''),
      description: plainMarkdown(description),
      updates: updates.split('\n  - ').filter(Boolean).map(plainMarkdown),
    });
  }
  checklists.set(phase, tasks);
}

export function phaseTasks(phase: string): readonly PhaseTask[] {
  return checklists.get(phase) ?? [];
}

for (const [phase, status] of releases) {
  const tasks = phaseTasks(phase.split(' · ')[0]);
  if (tasks.length && tasks.every((task) => task.complete) !== (status === 'Released')) {
    throw new Error(`Release status disagrees with the checklist for Phase ${phase}`);
  }
}

const currentTasks = currentPhase ? phaseTasks(currentPhase) : [];
export const progress = {
  complete: currentTasks.filter((task) => task.complete).length,
  total: currentTasks.length,
};

// The chapters that scripts/build-book.mjs compiled, with their samples.
import data from '../../target/book.json';

export interface Figure {
  kind: string;
  title: string;
  source?: string;
  command?: string;
  output?: string;
  /** What the program wrote to standard error. */
  errors?: string;
  program?: string;
  steps?: { command: string; output: string; errors?: string }[];
}

export interface Chapter {
  slug: string;
  title: string;
  summary: string;
  content: { html?: string; figure?: Figure }[];
}

export const parts = data as { title: string; chapters: Chapter[] }[];
export const chapters = parts.flatMap((part) => part.chapters);

import { defineConfig } from 'astro/config';
import { unified } from '@astrojs/markdown-remark';
import { fileURLToPath } from 'node:url';
import necrosis from './src/lib/necrosis-grammar.mjs';
import { referenceSections } from './src/lib/reference-sections.mjs';

export default defineConfig({
  output: 'static',
  publicDir: './target/public',
  base: process.env.NECROSIS_SITE_BASE || '/',
  build: { format: 'file' },
  markdown: {
    processor: unified({ remarkPlugins: [referenceSections] }),
    shikiConfig: {
      theme: 'dark-plus',
      langs: [necrosis],
      // Shiki makes the blocks focusable, so that the keyboard can scroll them.
      transformers: [{ pre: ({ properties }) => { Object.assign(properties, { role: 'group', 'aria-label': 'Code' }); } }],
    },
  },
  vite: {
    server: {
      fs: {
        allow: [fileURLToPath(new URL('..', import.meta.url))],
        // Keep Vite's default deny rules when adding the separate lab root.
        deny: [
          '.env',
          '.env.*',
          '*.{crt,pem,key,p12,pfx,cer,der}',
          '.npmrc',
          '.yarnrc.yml',
          '**/.git/**',
          fileURLToPath(new URL('./lab/**', import.meta.url)).replaceAll('\\', '/'),
        ],
      },
    },
  },
  devToolbar: { enabled: false },
});

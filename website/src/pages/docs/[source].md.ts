import type { APIRoute, GetStaticPaths } from 'astro';
import roadmap from '../../../../necrosis-plan-v0.1.md?raw';
import spec from '../../../../necrosis-spec-v0.3.md?raw';

const sources = {
  'necrosis-plan-v0.1': roadmap,
  'necrosis-spec-v0.3': spec,
};

export const getStaticPaths: GetStaticPaths = () =>
  Object.entries(sources).map(([source, contents]) => ({ params: { source }, props: { contents } }));

export const GET: APIRoute = ({ props }) =>
  new Response(props.contents, { headers: { 'Content-Type': 'text/markdown; charset=utf-8' } });

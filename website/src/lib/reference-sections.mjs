// Keep the language reference focused on programming and preserve its public anchors.
const chapters = new Set([3, 4, 5, 6, 7, 8, 9, 10, 11, 14, 15]);

function headingText(node) {
  return node.value ?? node.children?.map(headingText).join('') ?? '';
}

export function referenceSections() {
  return (tree, file) => {
    if (!file.path?.endsWith('necrosis-spec-v0.3.md')) return;
    let include = false;
    tree.children = tree.children.filter((node) => {
      if (node.type === 'heading' && node.depth === 2) {
        const first = node.children[0];
        const match = first?.type === 'text' && first.value.match(/^(\d+)\. /);
        include = Boolean(match && chapters.has(Number(match[1])));
      }
      return include;
    });
    for (const node of tree.children) {
      if (node.type === 'heading') {
        const id = headingText(node).normalize('NFKD').toLowerCase()
          .replace(/[^\w\s-]/g, '').trim().replace(/[\s-]+/g, '-');
        node.data = { ...node.data, hProperties: { ...node.data?.hProperties, id } };
      }
      if (node.type === 'code' && node.lang === 'ebnf') node.lang = 'text';
    }
  };
}

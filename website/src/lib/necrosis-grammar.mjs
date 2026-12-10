export default {
  name: 'necrosis',
  scopeName: 'source.necrosis',
  fileTypes: ['nc'],
  patterns: [
    { name: 'comment.line.double-slash.necrosis', match: '//.*$' },
    { name: 'comment.block.necrosis', begin: '/\\*', end: '\\*/' },
    {
      name: 'string.quoted.double.necrosis',
      begin: '"',
      end: '"',
      patterns: [{ name: 'constant.character.escape.necrosis', match: '\\\\.' }],
    },
    { name: 'constant.numeric.necrosis', match: '\\b[0-9]+(?:\\.[0-9]+)?\\b' },
    { name: 'keyword.control.necrosis', match: '\\b(?:rite|vessel|mut|tissue|graft|expose|fossil|surface|pulse|token|derived|ambient|when|impl|if|else|for|in|while|match|continue|break|return|as)\\b' },
    { name: 'storage.type.necrosis', match: '\\b(?:int|bool|float|str|char|void)\\b' },
    { name: 'constant.language.necrosis', match: '\\b(?:true|false|None)\\b' },
  ],
};

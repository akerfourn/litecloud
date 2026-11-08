import type { RootContent } from 'hast';

export interface HighlightToken {
  text: string | null;
  classes: string;
  children: HighlightToken[];
}

export function safeTokens(nodes: RootContent[]): HighlightToken[] {
  const tokens: HighlightToken[] = [];
  for (const node of nodes) {
    if (node.type === 'text') tokens.push({ text: node.value, classes: '', children: [] });
    if (node.type === 'element') {
      const values = node.properties.className;
      let classes = '';
      if (Array.isArray(values))
        classes = values
          .filter((value) => typeof value === 'string' && /^[\w-]+$/.test(value))
          .join(' ');
      tokens.push({ text: null, classes, children: safeTokens(node.children) });
    }
  }
  return tokens;
}

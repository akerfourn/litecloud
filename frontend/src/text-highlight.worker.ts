import { common, createLowlight } from 'lowlight';
import type { HighlightToken } from './text-highlight';
import { safeTokens } from './text-highlight';

export interface HighlightRequest {
  text: string;
  language: string;
}
export interface HighlightResult {
  tokens: HighlightToken[] | null;
}
const lowlight = createLowlight(common);
self.onmessage = (event: MessageEvent<HighlightRequest>) => {
  let tokens: HighlightToken[] | null = null;
  try {
    if (event.data.text.length <= 100000 && lowlight.registered(event.data.language)) {
      tokens = safeTokens(lowlight.highlight(event.data.language, event.data.text).children);
    }
  } catch {
    tokens = null;
  }
  const result: HighlightResult = { tokens };
  self.postMessage(result);
};

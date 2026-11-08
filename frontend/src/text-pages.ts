export const TEXT_PAGE_CHARACTERS = 99999;

function boundary(text: string, page: number): number {
  const position = Math.min(page * TEXT_PAGE_CHARACTERS, text.length);
  const current = text.charCodeAt(position);
  const previous = text.charCodeAt(position - 1);
  if (current >= 0xdc00 && current <= 0xdfff && previous >= 0xd800 && previous <= 0xdbff) {
    return position - 1;
  }
  return position;
}

export function textPage(text: string, page: number): string {
  return text.slice(boundary(text, page), boundary(text, page + 1));
}

export function quotaBytes(value: string): number | null {
  const gibibytes = Number(value);
  const bytes = Math.round(gibibytes * 1024 ** 3);
  if (!Number.isFinite(gibibytes) || !Number.isSafeInteger(bytes) || bytes <= 0) return null;
  return bytes;
}

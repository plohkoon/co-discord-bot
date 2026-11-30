/** Rails' `pluralize(count, word)` for words that just take an "s". */
export function pluralize(count: number, word: string): string {
  return `${count} ${count === 1 ? word : `${word}s`}`;
}

/** Translation status const values */
export const TranslationStatus = {
  Unprocessed: 0,
  Translated: 1,
  Skip: 2,
  Review: 3
} as const;

/** Union type derived from TranslationStatus const */
export type TranslationStatus = (typeof TranslationStatus)[keyof typeof TranslationStatus];

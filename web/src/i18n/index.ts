import { en, type TranslationKey } from './en';
import { th } from './th';
import type { LanguageCode } from '../types/api';

export type { TranslationKey };

const dicts: Record<LanguageCode, Record<TranslationKey, string>> = { en, th };

export function translate(lang: LanguageCode, key: TranslationKey): string {
  return dicts[lang]?.[key] ?? en[key] ?? key;
}

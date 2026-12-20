import { en, type TranslationDict, type TranslationKey } from './en';
import { pt } from './pt';

export type Language = 'en' | 'pt';

export const LANGUAGE_NAMES: Record<Language, string> = {
  en: 'English',
  pt: 'Português',
};

export const translations: Record<Language, TranslationDict> = {
  en,
  pt,
};

export type { TranslationKey };

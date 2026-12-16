# Internationalization

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects with user-facing content
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

Internationalization (i18n) MUST be considered from the start of every project.
Adding it later is costly and error prone. This standard defines binding rules
for translation architecture, formatting and completeness.

## 2. Translation architecture

- All user-facing text MUST be externalized into translation resources.
- Text MUST be referenced by stable, meaningful keys.
- Translation resources MUST be versionable and reviewable like source code.
- The architecture MUST support adding a language without changing application
  logic.

## 3. No hard coded UI text

- User-facing strings MUST NOT be hard coded in components, templates or
  business logic.
- Strings assembled by concatenation MUST be avoided where grammar, word order
  or gender may differ between languages.
- Strings containing variables MUST use placeholders supported by the i18n
  framework.

## 4. Fallback languages

- Each project MUST define a fallback language.
- Missing translations MUST fall back to the defined fallback language.
- A missing translation MUST be detectable and MUST NOT silently show an empty
  string or an internal key to the user.

## 5. Pluralization

- Plural forms MUST use the pluralization mechanism of the i18n framework.
- Language-specific plural rules MUST NOT be hard coded.
- Zero, one, few, many and other forms MUST be handled where the language
  requires them.

## 6. Dynamic content

- Dynamically generated content MUST be translatable where it is user-facing.
- Content from external sources MUST be treated as untrusted input.
- Right-to-left languages MUST be supported at the layout level where those
  languages are in scope.

## 7. Date and time formats

- Dates and times MUST be formatted using the locale, not a fixed format.
- Time zones MUST be stored and handled explicitly.
- Persisted timestamps SHOULD use a defined, unambiguous representation.

## 8. Currencies

- Currency amounts MUST be formatted using the locale.
- The currency MUST be stored and represented explicitly, not only as a number.
- Rounding rules MUST be defined and applied consistently.

## 9. Number formats

- Numbers MUST be formatted using the locale (separators, grouping).
- Input parsing MUST accept the locale's expected input format.

## 10. Regional specifics

- Measurement units, addresses, names and other regional specifics MUST be
  handled where relevant.
- Assumptions based on a single region MUST NOT be hard coded.

## 11. Translation completeness

- Untranslated keys MUST be detectable in CI or in a documented review step.
- Shipping a new user-facing string without its translation resources MUST NOT
  happen silently.
- The set of required languages MUST be documented per project.

# Appendix C. Typing Devanagari

**There is no obligation to use a Devanāgarī keyboard.** All of
Agni's syntax — keywords, types, native functions, digits (`0`–`9`)
and statement terminators (`;`) — has an exact ASCII Latin
transliteration, and both scripts are strictly equivalent within the
same source file (appendix A).

**NFC normalization.** Identifiers and string literals are normalized
to NFC at lexing (Latin/Greek/Cyrillic/Devanāgarī composition +
hangul): an accented letter or a combining matra written in decomposed
form designates the same name and the same string as its composed
form. Canonical decomposition is complete before composition: a
Devanāgarī letter with nukta (क़, U+0958, whose composition is
excluded by Unicode) yields the same token as क followed by the
nukta, both under the decomposed form the standard prescribes.
Diagnostics keep the original source text.

## Keyboard layouts

- **Phonetic keyboards (recommended to start with).** Keystrokes
  follow the Latin pronunciation (`ka` → `क`, final `m` + virāma →
  `म्`). On Linux: `ibus-m17n` or `fcitx5-m17n` (`hi-itrans`,
  `sa-itrans`, `hi-phonetic`, or XKB *Indian — Hindi (Bolnagri)*). On
  macOS: *Devanāgarī — QWERTY*. On Windows: the *Phonetic* layout for
  Hindi or Sanskrit.
- **InScript keyboard.** The standardized layout on Linux (`in`),
  Windows and macOS: vowels on the left, consonants grouped by
  articulation point on the right, a dedicated key for the virāma
  (`्`).

## Digits, dandas and useful diacritics

| Category | Characters | Agni equivalent / typing |
| :--- | :--- | :--- |
| Devanāgarī digits | `० १ २ ३ ४ ५ ६ ७ ८ ९` (U+0966–U+096F) | Identical to `0 1 2 3 4 5 6 7 8 9` |
| Danda / double danda | `।` (U+0964) · `॥` (U+0965) | Identical to `;` at the end of a statement |
| Virāma / halant | `्` (U+094D) | Removes the inherent vowel *a*: e.g. `य` + `्` + `म` + `्` in `कार्यम्` |
| Anusvāra / visarga | `ं` (U+0902) · `ः` (U+0903) | E.g.: `पूर्णाङ्कः` (`purnanka`), `दशांशः` (`dashamsha`) |

Note that the dandas, although they belong to the Devanāgarī Unicode
block, are never part of an identifier: `क॥` reads as `क` followed by
a danda.

**Editing tip.** On Linux (GTK/terminal), type any character by its
Unicode code with `Ctrl`+`Shift`+`U`, the code, then `Enter` (for
example `0964` for `।`). The VS Code extension `editors/vscode-agni`
provides syntax highlighting for both scripts.

# PLAN_P2AD — Modules `binary` et `base64` (stdlib)

Item P3 du TODO (ligne 345) : **`binary`** (lecture/écriture
binaire et endianness) & **`base64`**. Implémentation en Agni pur
dans `std/binary.ag` (API latine `binary_*`/`base64_*`).

## Décisions

- **D1. Entiers ↔ octets.** `binary_u64_bytes(v, little_endian)
  -> shreni[u8]` (8 octets), `binary_u32_bytes` (4) ;
  `binary_i64_bytes`/`binary_i32_bytes` délèguent par cast bits.
  Lectures : `binary_read_u64(b, offset) -> Option<u64>`,
  `binary_read_u32`, `binary_read_u8`, `binary_read_i64`/
  `binary_read_i32` par reinterpretation du cast — `Option`
  (`std/vikalpa.ag`) `शून्यम्` si offset+taille dépasse.
- **D2. Flottants.** Pas de conversion bits↔f64 en vague 1 (aucun
  cast de réinterprétation dans le langage ; les builtins
  runtime dédiés restent une extension possible).
- **D3. Base64.** `base64_encode(data) -> vakyam` (alphabet
  standard, remplissage `=`), `base64_decode(s) -> Option<vakyam>`
  : rejets propres (longueur non multiple de 4, caractère hors
  alphabet, remplissage mal placé) en `शून्यम्`, jamais de panic.
- **D4. Borne de vague.** Pas de base64url ni de décodage
  tolérant aux blancs, pas de lecture/écriture de fichiers
  (couverte par `os_read_bytes`/`os_write_bytes`), pas de
  VARINT LEB128 doublon (déjà `varint_encodage`).

## Étapes

- [ ] Plan (ce commit).
- [ ] `std/binary.ag` : conversions u8/u32/u64/i32/i64 (deux
  bouts), lectures Option, base64 encode/decode ; import `mula.ag`.
- [ ] Fixture `run/binary_base64.ag` (aller-retours LE/BE,
  bornes Option, vecteurs base64 connus dont remplissages 1 et 2,
  rejets invalides).
- [ ] Docs : § stdlib, TODO ligne 345 cochée, bilan.

## Bilan

> À remplir en clôture.

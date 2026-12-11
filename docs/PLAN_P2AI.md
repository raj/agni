# PLAN_P2AI — Conversions bits `f64` pour `binary`

Reste identifié en P2AD (D2) : les conversions d'entiers ↔ octets
existent, pas la réinterprétation des bits flottants — aucun cast
de réinterprétation dans le langage. Cette vague ajoute les deux
builtins dédiés, sur le patron de `varint_decodage`.

## Décisions

- **D1. Builtins.** `binary_f64_bytes(v: dashamsha, little_endian:
  satyam) -> shreni[u8]` (8 octets, nouvellement alloué) ;
  `binary_read_f64(b, offset, little_endian) -> (dashamsha,
  satyam)` : `(0.0, mithya)` si `offset+8` dépasse, sinon
  `(valeur, satyam)`. Runtime : `agni_f64_bytes` /
  `agni_f64_from_bytes` (`memcpy` des bits + permutation LE/BE).
- **D2. Cohérence.** Même style que `binary_read_u64` (Option)
  transposé en retours multiples `(valeur, succès)` — un
  `Option<dashamsha>` serait tout aussi valide ; le couple suit
  le précédent `string_parse_float`.
- **D3. Borne.** Pas de `f32` (le langage n'a pas de stockage
  f32 compact distinct), pas de NaN/inf littéraux.

## Étapes

- [ ] Plan (ce commit).
- [x] Runtime C : `agni_f64_bytes`, `agni_f64_from_bytes` ;
  déclarations LLVM.
- [x] Typeur+codegen : builtins `binary_f64_bytes`,
  `binary_read_f64` (tuple `(double, i1)` par `insertvalue`).
- [x] Fixture `run/binary_base64.ag` étendue (octets exacts de
  1.5 en LE/BE, aller-retour, borne Option-style en échec).
- [x] Docs : commentaire d'en-tête de `std/binary.ag`, § stdlib,
  bilan (la ligne TODO 345 reste cochée, mention complétée).

## Bilan

> **Bilan bits f64 (rempli en clôture, commit de base `866e7ab`).**
>
> - **Tests unitaires** : 309 inchangé (fixture e2e étendue, `-O0`/`-O2` par le harnais).
> - **Livré** : `binary_f64_bytes`/`binary_read_f64` — octets exacts de 1.5 vérifiés (248/63), aller-retour et borne en échec `(0.0, mithya)`.
> - **Inattendus** : `emit_convert` ne convertit pas `satyam -> i64` — le `zext` de l'argument endian est émis explicitement dans les deux bras.
> - **Reste** : aucun pour ce périmètre ; la ligne TODO 345 est désormais complète au sens D5 du plan P2AD complété.

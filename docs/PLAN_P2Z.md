# PLAN_P2Z — `vakya` complet sur tranches `u8` (stdlib)

Item P2 du TODO (ligne 336) : noyau `std`/vakya complet sur
tranches `u8[:]` — `find`, `trim`, `split`, `words`, `join`,
`replace`, `starts_with`, `ends_with`, `to_lower`, `to_upper`,
`compare`. Implémentation en Agni pur dans `std/vakya.ag`
(API latine `string_*`, cohérente avec les alias existants).

## Décisions

- **D1. API.** `string_find` (indice ou −1), `string_starts_with`,
  `string_ends_with` → `satyam` ; `string_trim` (espaces ASCII) ;
  `string_replace` (non-recouvrante, `from` vide = copie) ;
  `string_split` par séparateur chaîne (champs vides conservés,
  séparateur vide = chaîne entière en un champ) ;
  `string_words` (mots des blancs ASCII, sans vides) ;
  `string_join(parts, sep)` ; `string_compare` (délègue au
  builtin, signe seulement) ; `string_to_lower`/`string_to_upper`
  **ASCII uniquement** (les octets ≥ 128 passent inchangés).
- **D2. Implémentation.** Balayages octet par octet construisant
  de nouvelles `shreni[u8]` ; pas de builtin nouveau — tout repose
  sur `vakya_*` existants et l'indexation `u8`.
- **D3. Borne de vague.** Pas de regex, pas de casse Unicode
  (accents/combinaisons laissés tels quels, documenté), pas de
  parsing/formatage numérique nouveau (déjà couverts par
  `parse_int`/`parse_float`/`format`).

## Étapes

- [ ] Plan (ce commit).
- [x] `std/vakya.ag` : helpers internes (`vakya_match_at`,
  `vakya_slice_str`, `vakya_is_space`) + les dix fonctions.
- [x] Fixture `run/vakya_complete.ag` (chaque fonction, cas limites :
  aiguille vide/absente, remplacements recouvrants, champs vides).
- [x] Docs : § stdlib de la référence (lignes du tableau vakya),
  TODO ligne 336 annotée, bilan.

## Bilan

> **Bilan vakya complet (rempli en clôture, commit de base `b9c2ac6`).**
>
> - **Tests unitaires** : 309 inchangé (Agni pur) ; suite e2e/cli/API verte. **Fixture ajoutée** : `run/vakya_complete.ag`.
> - **Livré** : les dix fonctions `string_*` dans `std/vakya.ag` (find, starts/ends_with, compare, trim, replace non-recouvrant, split à champs vides conservés, words, join, casse ASCII).
> - **Inattendus** : aucun — `vakya_match_at` borné rend la recherche et les préfixes/suffixes trivialement sûrs ; la casse laisse les continuations UTF-8 intactes par construction (seuls les octets ASCII sont touchés).
> - **Reste** : ligne 337 (parsing non-paniquant à retours multiples, `div_euclid`/`rem`/`sort`), casse Unicode et regex.

# PLAN_P2AM — Variantes `u8[]` et `u8[..N]` (clôture de la ligne 216)

Item P2 du TODO (ligne 216) : variantes **`u8[]`** et **`u8[..N]`**
(avec la famille de tableaux). Les deux types existent déjà comme
cas particuliers de la famille générique (`FrozenArray(u8)` vague
P2Q, `BoundedArray(u8, N)` vague P2P) ; il manque la preuve
épinglée dans la suite pour les éléments `u8` (chaînes comprises).

## Décisions

- **D1. Preuve par fixture.** `run/u8_variants.ag` : `u8[]`
  (littéral, écriture, `len`/`cap`, conversion vers `श्रेणी[u8]`
  puis affichage), `u8[..4]` (littéral borné, `push` jusqu'à la
  capacité, `pop`, `len`/`cap`, conversion depuis `u8[]`).
- **D2. Aucune sémantique nouvelle.** Si la fixture révèle un
  écart propre à `u8`, correction ciblée avec justification au
  commit ; sinon clôture documentaire seule.

## Étapes

- [ ] Plan (ce commit).
- [x] Fixture `run/u8_variants.ag` (+ `.stdout`).
- [x] Docs : TODO ligne 216 cochée (renvoi aux vagues P2P/P2Q),
  bilan. La ligne parente « Types primitifs & scalaires complets »
  reste ouverte pour ses autres volets (P3).

## Bilan

> **Bilan u8[]/u8[..N] (rempli en clôture).**
>
> - **Livré** : fixture `run/u8_variants.ag` verte à `-O0`/`-O2`, aucun écart propre à `u8` — les variantes sont les cas élément `u8` de la famille générique déjà livrés (P2P/P2Q).
> - **Reste** : la ligne parente « Types primitifs & scalaires complets » reste ouverte pour ses volets P3 (stockage compact varint, ligne 245).

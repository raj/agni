# PLAN_P2T — Longueurs `varint` : `u8[varint]` (tranche limitée)

Item P2 du TODO (ligne 212) : entier à longueur variable (LEB128,
1 à 10 octets). Tranche limitée assumée : la forme livrée est
celle citée par l'item, `u8[varint]` — tableau d'octets dont la
**longueur est encodée en LEB128 en tête**, données ensuite.
Le type scalaire `varint` autonome reste hors vague.

## Décisions

- **D1. Représentation.** `Type::VarintArray(elem)` (élément `u8`
  uniquement en vague 1, refusé sinon au typage) : poignée `i64*`
  vers `[zone en-tête 10 octets][octets…]` sur la pile de données.
  La longueur est encodée ULEB128 dans la zone (1 à 10 octets
  utiles, zéros au-delà — jamais lus) ; les données commencent
  toujours à l'offset 10, donc indexation et tranches restent
  directes. Helpers runtime : décodage/encodage validés
  (`agni_varint_len`, `agni_varint_from_bytes`, clone/promotion),
  panic sur en-tête invalide (>10 octets de continuation).
- **D2. Création.** Littéral `[104, 105]`, `[val; count]` et
  conversions par copie exacte depuis toute la famille `u8`
  (`श्रेणी[u8]`, tranche, `u8[k]`, `u8[..k]`, `u8[]`, `u8[..]`) ;
  vers la famille par copie/vues habituelles (`u8_family_parts`
  produit (données offset 10, longueur décodée)).
- **D3. Opérations.** Comme un figé : `len`/`cap` (= longueur
  décodée), indexation et écriture d'octet (contrôle contre la
  longueur décodée), tranches, itération, famille `u8`
  (`print`, `%s`, parsing… via les parties `(données, longueur)`),
  `push`/`pop`/`clear`/`resize` refusés au typage (la longueur est
  encodée à la construction). `copy()` rend un `u8[varint]`.
- **D4. Promotion.** Clone runtime dédié copiant
  `10 + len` octets (longueur décodée) ; pas de recursion
  (élément `u8` scalaire).
- **D5. Borne de vague.** Pas de scalaire `varint` autonome, pas
  d'éléments non-`u8`, pas de champs `T[varint]` génériques —
  le type reste une poignée comme les autres tableaux à pile.
  Les lignes TODO 245/249 (champs/variantes inline, sérialisation)
  restent ouvertes.

## Étapes

- [ ] Plan (ce commit).
- [x] Type `VarintArray` : layout, parseur suffixe `[varint]`,
  validation (élément `u8`), conversions, résolution, monomorphisation.
- [x] Runtime C : encodage/décodage LEB128 validé, création,
  clone/promotion, accès élément contrôlé ; déclarations LLVM.
- [x] Typeur : indexation, itération, méthodes (len/cap, refus
  des mutations de longueur), famille `u8`.
- [x] Codegen : parties `(données, longueur)` à offset 10,
  création/conversions, tranches, itération, `copy()`, promotion.
- [x] Fixtures : `run/varint_array.ag` (littéral, conversions,
  index/tranche/itération, affichage chaîne, longueurs 125/128/300
  aux frontières LEB128), `fail/` (push refusé, élément non-u8
  refusé), test unitaire typeur + test runtime (aller-retour
  longueurs frontières via fixtures).
- [x] Docs : § Tableaux, TODO ligne 212 (annotée tranche limitée), bilan.

## Bilan

> **Bilan u8[varint] (rempli en clôture, commit de base `0ae0b47`).**
>
> - **Tests unitaires** : 301 → 302. **Fixtures ajoutées** : `run/varint_array.ag`, `fail/varint_push.ag`, `fail/varint_elem.ag`, `panic/varint_index.ag`.
> - **Livré** : `u8[varint]` — en-tête LEB128 validé dans une zone de 10 octets, données à offset fixe 10 ; littéraux/répétition/conversions exactes, len/cap décodés, indexation contrôlée, tranches, itération, famille u8, `copy()`/promotion dédiées, refus typés des mutations et des éléments non-u8.
> - **Inattendus** : deux insertions de bras perdues dans des lots d'édition avortés (branche runtime de `try_shreni_convert` attrapée par l'IR : le wrap `श्रेणी` lu à offset 10 donnait des zéros) ; les insertions par motif large ont touché trois sites du codegen, réparés par contexte.
> - **Reste** : scalaire `varint` autonome, `T[varint]` éléments non-u8, champs/variantes inline `u8[varint]` (lignes 245/249).

# PLAN_P2U — Croissant-rétrécissant `T[>..<]` et `T[>..]` grow-only

Items P2 du TODO (lignes 174-175) : `T[>..]` est **croissant
uniquement** ; `T[>..<]` est croissant **et** rétrécissant.
Aujourd'hui `श्रेणी[T]` ≡ `T[>..]` accepte déjà `pop`/`clear`/
`resize` (P2 vague E) — cette vague rend la distinction réelle :
`T[>..]` refuse le rétrécissement au typage, `T[>..<]` reçoit le
comportement actuel des `श्रेणी`.

## Décisions

- **D1. Type.** `Type::GrowShrinkArray(elem)`, suffixe `[>..<]`,
  affichage `T[>..<]`. Même représentation et même pile propre que
  `श्रेणी[T]` (poignée `[len][éléments…]`, variable locale sur pile
  dédiée) : tout le codegen `श्रेणी` s'applique, y compris la
  promotion et `copy()` (qui rend un `T[>..<]`).
- **D2. Règle de rupture assumée.** `pop`/`clear`/`resize` sur une
  `श्रेणी` (`T[>..]`) sont **refusés au typage** (message dédié
  renvoyant à `T[>..<]`) — alignement sur la ligne 174 déjà cochée
  « croissant uniquement ». Les fixtures `array_shrink*`,
  `array_pop_*` migrent vers `T[>..<]` (leurs `.err` de blocage de
  vues restent inchangés). Aucun code `std/`/exemples n'utilise le
  rétrécissement de `श्रेणी`.
- **D3. Conversions.** `T[>..<]` ↔ `श्रेणी` par **copie** (comme une
  tranche → `श्रेणी`) : la variable cible garde ses règles
  (pile propre si locale croissante). Conversions famille complètes
  des deux côtés.
- **D4. Borne de vague.** Pas d'autre changement aux règles
  d'éligibilité : `T[>..<]` suit exactement les règles actuelles
  des `श्रेणी` (variable locale croissante ou champ ; blocage des
  vues ; jamais paramètre/référence/temporaire).

## Étapes

- [ ] Plan (ce commit).
- [ ] Type `GrowShrinkArray` : layout (poignée), parseur `[>..<]`,
  validation, conversions, résolution, monomorphisation.
- [ ] Typeur : `T[>..]` refuse pop/clear/resize (message dédié) ;
  `T[>..<]` suit les règles `श्रेणी` actuelles (croissance en
  pile propre incluse) ; `copy()` → `T[>..<]`.
- [ ] Codegen : partage total des chemins `श्रेणी` (push pile
  propre, shrink, promotion rapide et récursive, deep copy).
- [ ] Fixtures migrées vers `T[>..<]` : `run/array_shrink.ag`,
  `fail/array_shrink_{view,slice}.ag`, `fail/array_pop_param.ag`,
  `panic/array_pop_empty.ag` ; nouvelles : `run/grow_shrink.ag`
  (conversion copie dans les deux sens), `fail/shreni_shrink.ag`
  ; test unitaire typeur.
- [ ] Docs : § Tableaux (rétrécissement réservé à `T[>..<]`),
  TODO lignes 174/175, bilan.

## Bilan

> À remplir en clôture.

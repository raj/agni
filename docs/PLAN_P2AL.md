# PLAN_P2AL — `slot_pool` et `slice_pool` stdlib

Item P3 du TODO (ligne 340) : **`slot_pool<T>` & `slice_pool<T>`** :
gestion de graphes, caches et entités à durée de vie non-LIFO avec
freelist. Implémentation en Agni pur dans `std/pool.ag`.

## Décisions

- **D1. SlicePool.** `SlicePool<T> { buf: T[>..<], used }` :
  allocation bump `alloc_slice(count, fill) -> T[:]` (vue sur le
  tampon, capacité doublée au besoin, remplissage explicite),
  `reset()` remet `used` à zéro sans réallouer, `used()`/
  `capacity()`. Validité des tranches : jusqu'au prochain
  `alloc_slice` qui fait croître le tampon ou `reset` (documenté,
  comme les vues de la pile commune).
- **D2. SlotPool.** `SlotPool<T> { items, free_list, live, n }` :
  `alloc(default) -> index` (réutilise la tête de freelist LIFO
  ou pousse en fin), `get(idx) -> Option<T>`, `set(idx, v) ->
  satyam`, `free(idx) -> satyam` (double libération = `mithya`),
  `len()` (slots vivants), `capacity()`, `clear()` (tout libérer,
  capacité conservée).
- **D3. Borne.** Pas de génération anti-ABA dans les indices
  (un index libéré puis réalloué est réutilisé tel quel), pas de
  thread-safety au-delà des tâches Agni ordinaires (pool confiné
  à un thread comme les autres conteneurs).

## Étapes

- [ ] Plan (ce commit).
- [x] `std/pool.ag` : SlicePool et SlotPool génériques + méthodes ;
  import dans `std/mula.ag`.
- [x] Fixture `run/pool_module.ag` (tranches successives, reset et
  réutilisation, croissance ; slots : alloc/free/réallocation
  LIFO, double-free refusé, get absent en Option).
- [ ] Docs : § stdlib, TODO ligne 340 cochée, bilan.

## Bilan

> À remplir en clôture.

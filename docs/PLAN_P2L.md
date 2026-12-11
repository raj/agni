# PLAN_P2L — `copy()`, `memcpy()`, `memset()`

Restes P2 de la ligne TODO 334 (natives) et mécanisme explicite de
l'item 278 (copie explicite) — sans encore interdire la copie implicite
(le bannissement reste un chantier séparé : il casserait la stdlib
actuelle qui copie les tableaux partout).

## Décisions

- **D1. `copy(x)` / `प्रतिलिपि(x)`.** Copie **profonde** : les `श्रेणी`
  (et tranches/tableaux fixes vus comme sources) sont réallouées et
  remplies d'éléments copiés récursivement ; les `रूपम्` sont recopiées
  champ par champ (les champs `श्रेणी` sont donc détachés) ; les
  scalaires passent inchangés ; une référence est déréférencée d'abord.
  Résultat frais au niveau courant (provenance comme un littéral).
- **D2. `memcpy(dst, src)`.** Les deux arguments sont des familles de
  tableaux (`श्रेणी`/tranche/`T[k]`, références comprises) de même type
  d'élément ; copie `min(len(dst), len(src))` éléments dans le stockage
  de `dst` (mutations visibles par les alias existants). Rend `शून्यम्`.
- **D3. `memset(dst, val)`.** Remplit chaque élément de `dst` avec `val`
  (vérifié contre le type d'élément). Rend `शून्यम्`.
- **D4. Garde-fous.** `dst` capturé par une tâche (écriture) refusé
  comme le `push` ; captures en lecture de `src`/`val` libres.

## Étapes

- [x] Plan (ce commit).
- [x] Builtins : table + signatures factices, dispatch spécialisé
  (`check_copy`/`check_memcpy`/`check_memset`), codegen (copie profonde
  récursive, boucles de remplissage factorisées), réservation des noms
  pour `extern`.
- [x] Fixtures : `run/copy_mem.ag` (copie profonde détachée, memcpy
  partiel min, memset, fixe→`श्रेणी`), `fail/` (memcpy types
  incompatibles, memset valeur fausse, copy arité).
- [x] Docs : § Tableaux + annexe B, TODO 334 (memcpy/memset/copy faits)
  et 278 (note : mécanisme livré, bannissement différé), bilan.

## Bilan

> **Bilan copy/memcpy/memset (rempli en clôture, commit de base `a4579d9`).**
>
> - **Tests unitaires** : 286 → 287. **Fixtures ajoutées** : `run/copy_mem.ag`, `fail/copy_memcpy_types.ag`, `fail/copy_memset_type.ag`.
> - **Livré** : `copy` profond récursif (réallocation des `श्रेणी`, champs détachés, tranches/fixes matérialisés en `श्रेणी`, scalaires inchangés), `memcpy` par `min(len)` entre familles de tableaux de même élément, `memset` de remplissage ; dispatch spécialisé typeur/codegen, boucles factorisées.
> - **Inattendus** : aucun bloquant. L'alias latin `pratilipi` a été ajouté (seul le devanagari était prévu).
> - **Reste** : bannissement de la copie implicite O(n) (item 278, mécanisme `copy()` désormais disponible), `print`/`format` typés.

# PLAN_P2V — Bannissement de la copie implicite des conteneurs (vague 1)

Item P2 du TODO (ligne 278) : interdire la copie implicite $O(n)$
des conteneurs redimensionnables (`T[>..]`) à l'affectation —
exiger `copy()` / `प्रतिलिपि()` explicite. `copy()` profond brut
est déjà livré (P2 vague L) ; la rupture de sémantique est traitée
ici, en vague limitée aux duplications identifiables.

## Décisions

- **D1. Sites refusés (typage).** Déclaration (`mana b = a;`,
  `mana b: shreni[T] = a;`) et réaffectation (`b = a;`) d'une
  variable `श्रेणी[T]` ou `T[>..<]` depuis un **lieu** (variable,
  champ, élément) du même type : ces sites recopient le contenu
  sur la pile propre de la cible. Message dédié nommant `copy()`.
- **D2. Sites conservés.** Littéraux, résultats d'appels (valeur
  fraîche/provenance gérée par la promotion), `copy()` explicite,
  conversions de famille typées (`tranche[T]`/`T[k]`/`T[..k]`/
  `T[]`/`T[..]` → `श्रेणी`, copies déjà explicites par le type),
  passages en paramètre et retours (poignées : aliasing documenté,
  aucune recopie du contenu au site), affectation d'un champ de
  `रूपम्` (poignée rangée, pas de recopie), types à stockage fixe
  (`T[k]`, `T[..k]` : valeurs, copie bornée statique assumée).
- **D3. Migration.** Les fixtures/stdlib/exemples utilisant les
  sites D1 basculent vers `copy(...)` explicite ; les `.err`
  existants sont inchangés sauf justification au commit.
- **D4. Borne de vague.** Pas d'interdiction sur les retours de
  lieux `श्रेणी` (promotion déjà cadrée par l'échappement), pas
  sur les champs de structures, pas sur `T[]`/`T[..]` (poignées
  aliasées sans recopie aux sites D1 — vérifié au codegen).

## Étapes

- [ ] Plan (ce commit).
- [ ] Typeur : refus D1 en déclaration et en réaffectation
  (`is_place_expr` + type cible `श्रेणी`/`T[>..<]`), message dédié.
- [ ] Migration des usages touchés (`copy()` explicite) dans
  fixtures, `std/`, exemples et tests unitaires existants.
- [ ] Fixtures : `run/` inchangées fonctionnellement (après
  migration), `fail/implicit_copy.ag`, `fail/implicit_copy_assign.ag` ;
  test unitaire typeur (refus déclaration/réaffectation, `copy()`
  accepté, appel accepté).
- [ ] Docs : référence (sémantique de copie), TODO ligne 278, bilan.

## Bilan

> À remplir en clôture.

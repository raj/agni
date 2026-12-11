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
- [x] Typeur : refus D1 en déclaration et en réaffectation
  (`is_place_expr` + type cible `श्रेणी`/`T[>..<]`), message dédié.
- [x] Migration des usages touchés (`copy()` explicite) dans
  fixtures, `std/`, exemples et tests unitaires existants.
- [x] Fixtures : `run/` inchangées fonctionnellement (après
  migration), `fail/implicit_copy.ag`, `fail/implicit_copy_assign.ag` ;
  test unitaire typeur (refus déclaration/réaffectation, `copy()`
  accepté, appel accepté).
- [x] Docs : référence (sémantique de copie), TODO ligne 278, bilan.

## Bilan

> **Bilan copie implicite (rempli en clôture, commit de base `93c2f2d`).**
>
> - **Tests unitaires** : 303 → 304. **Fixtures ajoutées** : `fail/implicit_copy.ag`, `fail/implicit_copy_assign.ag` ; migrées : `run/shreni_assign_in_scope.ag` (`copy()` explicite, sortie inchangée).
> - **Livré** : refus au typage des déclarations/réaffectations `श्रेणी[T]`/`T[>..<]` depuis un lieu du même type (message dédié nommant `copy()`) ; littéraux, appels frais, conversions de famille, paramètres/retours/champs conservés. Aucun `.err` existant modifié : les tests A3/B14 concernés attendent désormais le refus de copie (leur scénario d'échappement via alias de déclaration n'existe plus).
> - **Inattendus** : le refus initial visait aussi les conversions typées depuis un lieu (figé → `श्रेणी`), attrapé par les fixtures frozen/varint — restreint à l'égalité de type cible/source avant migration.
> - **Reste** : copies implicites via champs de `रूपम्` et retours de lieux (poignées, hors recopie — à décider si une vague 2 du durcissement est voulue).

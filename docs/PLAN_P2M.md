# PLAN_P2M — Fonctions d'ordre supérieur (sans closures sur tas)

Item P2 du TODO (ligne 253) : `विधिः` / lambdas passés en paramètres
de spécialisation, entièrement inlinées à la compilation.

## Décisions

- **D1. Type fonction.** Nouveau type `vidhi[T1, T2] -> R` (`Type::Vidhi`),
  valeur = pointeur de fonction LLVM transporté en `i8*` (bitcast aux
  sites d'appel). Les fonctions nommées deviennent des valeurs de ce
  type (`double` en position de valeur, résolu par le registre).
- **D2. Lambdas sans capture, soulevées.** `(params) => expr` (params
  typés ou inférés du contexte `vidhi` attendu) est soulevé par la
  monomorphisation en une fonction synthétique concrète
  (`agni_lambda_N`), corps = `pratigaccha corps`. Aucune capture en
  vague 1 : une variable libre du corps reste inconnue au typage de la
  fonction synthétique (refus naturel). `has_generics` couvre les
  lambdas pour forcer le passage.
- **D3. Appels indirects.** `f(args)` où `f` est une variable `vidhi`
  (ou une lambda appelée immédiatement via parenthèses) : vérifiés
  contre le type du callee, résumé inconnu conservateur (roots vides).
  La précédence reste : builtin > fonction nommée > variable `vidhi`.
- **D4. Pas de closures sur tas** : aucune capture, aucune fermeture —
  les valeurs sont des pointeurs de fonctions pures.

## Étapes

- [x] Plan (ce commit).
- [x] AST (`Type::Vidhi`, `ExprKind::Lambda`), parseur (type `vidhi[…]`,
  lambda `(params) => expr` avec retour-arrière), résolution.
- [x] Monomorphisation : soulèvement des lambdas en fonctions
  synthétiques (paramètres résolus depuis le contexte `vidhi` attendu
  ou les annotations), substitution dans les corps.
- [x] Typeur : validation `vidhi`, fonction-comme-valeur, appels
  indirects, provenance conservatrice.
- [x] Codegen : `i8*` + bitcasts, appels indirects, fonctions synthétiques
  émises comme les autres.
- [x] Fixtures : `run/hof_basic.ag` (fonction valeur, lambda immédiate,
  lambda stockée, paramètre `vidhi` générique spécialisé), `fail/`
  (capture vague 1, arité d'appel indirect).
- [x] Docs : § Fonctions, TODO ligne 253, bilan.

## Bilan

> **Bilan HOF (rempli en clôture, commit de base `a4579d9`).**
>
> - **Tests unitaires** : 286 → 289. **Fixtures ajoutées** : `run/hof_basic.ag`, `fail/hof_capture.ag`, `fail/hof_indirect_arity.ag`.
> - **Livré** : type `vidhi[T] -> R` (pointeur `i8*` + bitcasts), fonctions nommées comme valeurs, lambdas sans capture soulevées en synthétiques par la monomorphisation (paramètres inférés du contexte `vidhi` ou annotés), appels indirects par variables et immédiats vérifiés contre le type du callee, paramètres `vidhi[T] -> T` génériques spécialisés.
> - **Inattendus** : le masquage d'une fonction par une variable locale homonyme devait être respecté des deux côtés (l'exemple `parivartya.ag` — fonction et variable `गणकः` — l'a épinglé au codegen) ; les paramètres synthétiques `$T` des lambdas ne doivent pas passer par la substitution de la phase amont.
> - **Reste** : captures de variables (closures), déduction du type d'une lambda sans contexte ni annotation.

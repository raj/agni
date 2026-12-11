# PLAN_P2C — `guard cond else { … }`

Item P2 du TODO (ligne 181, Goose §16/§20) : la garde à sortie abrupte.

## Décisions

- **D1. Syntaxe.** `guard (cond) anyatha { … }` — mot-clé `बाह्यम्`-like
  réservé : `रक्षा` / `raksha` / `guard` (nouveau jeton `Guard`).
  Parenthèses optionnelles comme pour `यदि` ; `else` (identifiant latin)
  accepté à la place de `anyatha`. Instruction seulement, jamais une
  expression.
- **D2. Divergence exigée.** Le bloc `anyatha` doit se terminer par une
  sortie abrupte — `प्रतिगच्छ` (return), `त्यज` (break) ou `पुनः`
  (continue), y compris via un `यदि` dont les deux branches terminent :
  vérification syntaxique `block_terminates`, erreur dédiée sinon.
- **D3. Rétrécissement.** Le bloc `else` est vérifié sous la condition
  fausse, la suite sous la condition vraie : réutilise
  `refine_null` de la vague T? — `guard (r != null) else { return … }`
  déballe le type pour la suite du bloc (le « déballage » du TODO).
- **D4. Codegen.** Évaluation de la condition, saut conditionnel vers le
  bloc `else`, chute libre après. Aucun coût ajouté au chemin nominal.

## Étapes

- [ ] Plan (ce commit).
- [ ] Jeton/parseur (`StatementKind::Guard`), typeur (divergence,
  raffinement des deux côtés), codegen, et tous les parcours
  (`visit_stmts`, monomorphisation, résolution, `contains_async`…).
- [ ] Fixtures : `run/guard_basic.ag` (retour anticipé, garde de boucle
  avec break/continue, déballage `T?`), `run/guard_nested.ag` si utile ;
  `fail/` : else sans sortie abrupte, garde dans une expression.
- [ ] Tests unitaires parseur/typeur.
- [ ] Docs : section de référence (contrôle de flux), annexe mots-clés,
  TODO ligne 181 cochée ; suite complète finale ; bilan ci-dessous.

## Hors périmètre

- `defer` (item suivant du TODO, vague séparée).
- Rétrécissement au-delà des variables (voir PLAN_P2B, typage sensible
  au flux général).

## Bilan

> À remplir en clôture.

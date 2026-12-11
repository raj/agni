# PLAN_P2D — `defer { … }`

Item P2 du TODO (ligne 182) : nettoyage déterministe à toute sortie de portée.

## Décisions

- **D1. Syntaxe et portée.** `defer { … }` (mot-clé réservé `स्थगितम्` /
  `sthagitam` / `defer`), instruction seule. Sémantique de portée
  lexicale (comme Swift `defer`, pas Go fonction) : le bloc enregistré
  s'exécute à la sortie du bloc englobant — fin normale, `tyaj`,
  `punah`, `pratigaccha` (qui sort de tous les blocs englobants).
  Plusieurs `defer` dans la même portée : LIFO.
- **D2. Variables.** Le corps du `defer` est émis en ligne au point de
  sortie, dans le contexte de variables de la portée : il lit les
  variables à leur valeur courante à la sortie (capture par le slot,
  pas par copie à l'enregistrement), et peut les assigner — vérifié
  normalement (mutabilité, captures de tâches).
- **D3. Interdits.** `return`/`break`/`continue` interdits dans un corps
  `defer` (le parseur remet `loop_depth` à 0 dans le corps ; le typeur
  pose un drapeau `in_defer` refusant `pratigaccha`). Une boucle ou un
  bloc imbriqué dans le `defer` peut utiliser ses propres sorties.
- **D4. Ordre aux sorties.** Valeur de retour calculée d'abord, puis les
  `defer` (du plus interne au plus externe, LIFO par portée), puis
  jointure des tâches lancées par le corps, promotions et rollbacks de
  pile existants. Aux `break`/`continue` : `defer` des portées internes
  à la boucle avant les restaurations existantes.
- **D5. Limite vague 1.** Dans un bloc-expression `{ …; valeur }`, les
  `defer` de la tête s'exécutent avant l'évaluation de la valeur finale
  (le corps du bloc se termine avant elle dans l'émission actuelle).

## Étapes

- [x] Plan (ce commit).
- [x] Parseur (jeton, `StatementKind::Defer`, reset `loop_depth`),
  typeur (`in_defer`, corps vérifié dans un clone joint à la portée),
  codegen (`defer_scopes` dans `FnCtx`, `emit_defers_from`, émission
  dans `emit_return` et aux sauts de boucle, `LoopLabels.defer_depth`),
  tous les parcours.
- [x] Fixtures : `run/defer_basic.ag` (ordre LIFO, sortie de bloc, boucle
  par itération), `run/defer_return.ag` (retour anticipé depuis un bloc
  imbriqué, valeur déjà calculée), `run/defer_loop.ag` (break/continue) ;
  `fail/` : return dans defer, break dans defer hors boucle imbriquée.
- [x] Tests unitaires parseur/typeur.
- [x] Docs : § contrôle de flux ou modèle mémoire, annexe mots-clés,
  TODO ligne 182 cochée ; suite complète ; bilan.

## Hors périmètre

- Capture par copie à l'enregistrement (les arguments Go) : la vague 1
  lit les slots courants (D2).
- `defer` dans les littéraux de fonction / closures (inexistantes).

## Bilan

> **Bilan de la vague defer (rempli en clôture, commit de base `e4cfc6d`).**
>
> - **Tests** : 297 → 300 (unitaires 273 → 275). **Fixtures** : 197 → 202 (`run/` 80 → 83, `fail/` 104 → 106).
> - **Livré** : `स्थगितम्` / `defer` à portée lexicale, LIFO, lecture des variables à la sortie ; sorties couvertes : fin de bloc, `tyaj`/`punah` (y compris depuis des blocs imbriqués), `pratigaccha` simple/multiple/depuis `क्षेत्र` (valeur déjà calculée, defer avant jointure des tâches et rollbacks).
> - **Inattendu corrigé en cours de vague** : l'émission aux sorties abruptes dépilait les portées, ce qui supprimait le `defer` de fin d'itération normale après un `continue` généré plus tôt ; l'émission est maintenant sans dépilage (peek sur clones), verrouillé par `run/defer_loop.ag`.
> - **Reste** : retour longue distance (P3, inchangé) ; capture par copie à l'enregistrement non retenue (D2).

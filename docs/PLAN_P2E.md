# PLAN_P2E — `[val; count]`, `.pop()`, `.clear()`, `.resize()`, `.cap`

Items P2 du TODO (lignes 110, 177, 282, 334) : initialisation par
répétition et opérations de rétrécissement des `श्रेणी`, avec blocage
statique lorsqu'une vue (référence d'élément ou tranche) est active sur
le conteneur.

## Décisions

- **D1. `[val; count]`.** Syntaxe `[expr; expr]` en position de littéral
  de tableau. `count` est un entier évalué à l'exécution (panic si
  négatif) ; `val` est évalué **une fois** et copié `count` fois (les
  copies d'une poignée/`रूपम्` partagent comme dans un littéral).
  Sans cible typée : `श्रेणी[T]` croissante. Contre une cible
  `T[k]` fixe : `count` doit être une constante égale à `k` (vérifié par
  le typeur via l'évaluateur de constantes).
- **D2. Méthodes.** `pop()` rend le dernier élément (panic sur vide) ;
  `clear()` rend `shunyam` ; `resize(n)` rend le tableau (comme `योजय`
  en expression) et complète par des valeurs par défaut au-delà de la
  longueur courante ; `cap()` rend la capacité. Éligibilité calquée sur
  `योजय` : variable locale croissante ou champ de `रूपम्` seulement
  (pas paramètre, référence, élément, temporaire), mêmes gardes de
  capture. Noms latins en vague 1 (+ `क्षमता`/`kshamata` pour `cap`).
- **D3. Blocage du rétrécissement.** `pop`/`clear`/`resize` (et seuls
  eux — la réaffectation complète garde sa sémantique documentée) sont
  refusés sur un conteneur qui a une **vue créée avant l'opération dans
  la même fonction** : référence `&a[i]`/`&b.champ[i]` ou tranche
  `a[x..y]`. Analyse ordonnée par position source (une vue créée après
  le rétrécissement vise le nouveau contenu : autorisée). Intra-
  procédure, comme la garde `योजय` existante (limite documentée).
- **D4. Sémantique mémoire.** Sur une variable locale croissante (pile
  propre) : `pop`/`clear` restaurent le sommet de sa pile propre ;
  `resize` croissant alloue comme des `push` de valeurs par défaut.
  Sur un champ (pile commune) : ajustement de `len` dans l'en-tête, avec
  le repli existant si le champ n'est pas au sommet (la garde « vue
  vivante » interdit déjà le cas dangereux).

## Étapes

- [x] Plan (ce commit).
- [x] `[val; count]` : parseur (`ExprKind::RepeatLit`), typeur (cible
  fixe vérifiée, count entier, provence du conteneur frais), codegen
  (remplissage par boucle, une seule évaluation de `val`).
- [x] `.pop/.clear/.resize/.cap` : typeur (éligibilité comme `push`,
  blocage D3), codegen (len/sommet, valeurs par défaut), fixtures.
- [x] Docs : référence § Tableaux, TODO lignes 177/282/334, bilan.

## Hors périmètre

- Nouveaux layouts `T[]`/`T[..k]`/`T[..]`/`T[>..<]` (lignes 171-175).
- Blocage de la réaffectation complète de tableau (sémantique « vue
  figée » documentée en annexe C, inchangée).
- `copy()` explicite (ligne 278).

## Bilan

> **Bilan de la vague répétition/rétrécissement (rempli en clôture, commit de base `c563521`).**
>
> - **Tests** : 300 → 303 (unitaires 275 → 278). **Fixtures ajoutées** : `run/` +2 (`array_repeat`, `array_shrink`), `fail/` +4 (compte fixe, vue avant, tranche avant, paramètre), `panic/` +1 (`pop` sur vide).
> - **Livré** : `[val; count]` (val une fois, compte runtime, littéral exact contre `T[k]`) ; `pop`/`clear`/`resize`/`cap` sur variables croissantes et champs, blocage ordonné des vues créées avant l'opération, helpers runtime `agni_array_set_len`/`agni_array_cap`.
> - **Inattendus** : aucun bloquant. Points de vigilance vérifiés par sondes : `cap` d'une pile propre vaut toujours la longueur (sommet == fin du tableau) ; la croissance de champ hors sommet recopie en une fois dans `set_len` ; `pop`/`clear` ne touchent pas le sommet commun hors sommet (arène, sans effet de bord observable).
> - **Reste** : layouts `T[]`/`T[..k]`/`T[..]`/`T[>..<]`, blocage de la réaffectation complète (sémantique « vue figée » inchangée, assumée).

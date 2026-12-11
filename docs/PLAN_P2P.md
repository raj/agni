# PLAN_P2P — Tableaux à capacité bornée `T[..k]`

Item P2 du TODO (ligne 172) : tableau à capacité maximale statique `k`
et longueur variable, stockage inline sans Data Stack.

## Décisions

- **D1. Représentation.** `Type::BoundedArray(elem, k)` : en-tête
  `{ i64 len, [k × elem] }` en ligne (variable, champ, paramètre copié,
  retour par valeur comme les tableaux fixes). Taille statique connue —
  aucun accès paresseux à la pile commune. Syntaxe suffixe `T[..k]` ;
  `T[..]` (capacité runtime, ligne 173) reste refusé avec un message
  dédié.
- **D2. Création.** Littéral `[a, b]` contre cible bornée (longueur
  ≤ k, vérifiée au typage), `[val; count]` à compte constant ≤ k,
  littéral vide annoté. Conversions existantes : tranches/fixes →
  borné copient le contenu (longueur vérifiée à l'exécution par le
  runtime de copie des littéraux) ; borné → `श्रेणी`/tranche comme les
  fixes.
- **D3. Opérations.** Indexation bornée par la **longueur** (en-tête) —
  même machinerie que les tableaux fixes avec lecture de l'en-tête ;
  `len`/`cap` (= k) ; `push` borné par la capacité (panic runtime si
  pleine) sur variable ou champ ; `pop`/`clear`/`resize` par
  manipulation directe de l'en-tête (aucune recopie possible ni
  nécessaire — l'adresse est stable), avec le même blocage de vues que
  les `श्रेणी`. Itération `प्रति` sur la longueur courante.
- **D4. Borne de vague.** Pas de `T[..]` (capacité runtime) ni de
  `T[>..<]` (croissant-rétrécissant, ligne 175) dans cette vague ;
  les bornés ne sont pas des constantes `नित्यम्` initialisables
  (pas de variante de constante dédiée).

## Étapes

- [x] Plan (ce commit).
- [x] Type `BoundedArray` : layout (`ty.rs`), parseur suffixe, validation,
  conversions (`compatible`, `holds_ds`, littéraux bornés).
- [x] Typeur : indexation, méthodes (`len`/`cap`/`push`/`pop`/`clear`/
  `resize` avec les gardes existantes).
- [x] Codegen : type LLVM `{ i64, [k × T] }`, indexation par en-tête,
  push borné, rétrécissements par en-tête, tranches/itérration/params.
- [x] Fixtures : `run/bounded_array.ag` (création, push jusqu'à pleine,
  pop/resize, tranche, itération), `fail/` (littéral trop long, push
  via vue bloquée), `panic/` push au-delà de la capacité.
- [x] Docs : § Tableaux, TODO ligne 172, bilan.

## Bilan

> **Bilan T[..k] (rempli en clôture, commit de base `2e679eb`).**
>
> - **Tests unitaires** : 291 → 292. **Fixtures ajoutées** : `run/bounded_array.ag`, `fail/bounded_too_long.ag`, `fail/bounded_view_shrink.ag`, `panic/bounded_push_full.ag`.
> - **Livré** : type borné inline `{i64 len, [k × T]}` — littéraux et répétitions bornés, indexation par en-tête, `push` borné par panic, `pop`/`clear`/`resize` par en-tête avec blocage des vues, `len`/`cap`, tranches, itération, paramètres/retours par valeur, conversions de famille par copie bornée, promotion au retour.
> - **Inattendus** : le store-back du `push` (variable et champ) écrasait l'en-tête de longueur avec l'adresse du slot — réservé aux `श्रेणी` (corrigé, épinglé par la fixture) ; deux conditions de conversion dans `generate_expr_for_target` devaient chacune adopter le borné.
> - **Reste** : `T[..]` capacité runtime (ligne 173), constantes bornées `नित्यम्`.

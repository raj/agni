# PLAN_P2S — Tableaux à capacité runtime `T[..]`

Item P2 du TODO (ligne 173) : tableau à **capacité dynamique fixée à
la construction** et longueur variable bornée par cette capacité.

## Décisions

- **D1. Représentation.** `Type::DynBoundedArray(elem)` : poignée
  `i64*` vers une allocation de pile de données
  `[len i64][cap i64][cap × elem]` exactement dimensionnée à la
  capacité (helpers runtime `agni_array_new_dyn` /
  `agni_array_from_bytes_dyn` en vague 1, éléments zéro-initialisés).
  L'adresse ne bouge jamais : aucun `push` ne peut recopier.
- **D2. Création.** La capacité vaut la longueur à la construction :
  littéral `[a, b]` (cap = nombre d'éléments), `[val; count]`
  (cap = compte), conversion depuis la famille (cap = longueur
  source — sauf depuis un borné `T[..k]`, où cap = k, l'espace libre
  est préservé). Pas de syntaxe `make`/`reserve` en vague 1 : la
  capacité libre s'obtient par construction depuis un borné puis
  `clear`/`resize` descendants, ou conversion d'un borné.
- **D3. Opérations.** `len`/`cap` lisent les en-têtes ; `push` en
  place, **panic si pleine** (variable ou champ, receveur référence
  admis comme pour les bornés — adresse stable) ;
  `pop`/`clear`/`resize` par en-tête (resize borné par cap, panic
  si dépassée, zéro-remplissage en croissance) avec le même
  blocage des vues actives que les bornés ; indexation par la
  longueur ; tranches, itération, famille `u8`, conversions de
  famille, `copy()` profond préservant la capacité.
- **D4. Promotion.** Helpers runtime dédiés
  (`agni_promote_clone_dyn` / `agni_array_promote_dyn`) copiant
  `16 + cap × taille` octets : la capacité survit au retour.
- **D5. Borne de vague.** Pas de `T[>..<]` (ligne 175) ; pas de
  croissance au-delà de la capacité sous aucune forme ; un `T[..]`
  n'est pas une constante `नित्यम्`.

## Étapes

- [ ] Plan (ce commit).
- [x] Type `DynBoundedArray` : layout (`ty.rs`, poignée 8 octets),
  parseur suffixe `[..]` (l'erreur dédiée de P2P retirée), validation,
  conversions (`compatible`, `holds_ds`, littéraux), résolution et
  monomorphisation.
- [x] Runtime C : `agni_array_new_dyn`, `agni_array_from_bytes_dyn`,
  promotion dyn ; déclarations dans le header LLVM du codegen.
- [x] Typeur : indexation, itération, méthodes (`len`/`cap`/`push`/
  `pop`/`clear`/`resize` comme les bornés).
- [x] Codegen : pointeur d'élément à décalage 16, création exacte,
  conversions (cap source bornée préservée), tranches, push/
  rétrécissements par en-tête, `copy()`, promotion.
- [x] Fixtures : `run/dyn_bounded_array.ag` (création depuis littéral
  et répétition runtime, conversion avec cap préservée, push jusqu'à
  pleine, pop/resize/clear, champ, paramètre/retour promu),
  `fail/` (rétrécissement sur vue active), `panic/` (push au-delà de
  la capacité runtime, resize au-delà), test unitaire typeur.
- [x] Docs : § Tableaux, TODO ligne 173, bilan.

## Bilan

> **Bilan T[..] (rempli en clôture, commit de base `2dba4c8`).**
>
> - **Tests unitaires** : 300 → 301. **Fixtures ajoutées** : `run/dyn_bounded_array.ag`, `panic/dyn_push_full.ag`, `panic/dyn_resize_over.ag`, `fail/dyn_view_shrink.ag`.
> - **Livré** : type dyn-borné `[len][cap][cap × T]` — création littérale/répétition/conversions (cap préservée depuis borné/dyn), push en place borné par panic, pop/clear/resize par en-tête avec blocage des vues, indexation/tranches/itération/famille u8, champ/paramètre, `copy()` cap préservée, promotion dédiée préservant len+cap, génériques.
> - **Inattendus** : les bras littéral/répétition dyn ont failli être perdus dans un lot d'édition avorté (attrapés par le cas `u8[..]`) ; l'itération réutilise `ForContainer::Header` avec une base factice sur le slot `cap` (décalage +8 correct, contrôle contre cap inoffensif car idx < len ≤ cap).
> - **Reste** : `T[>..<]` (ligne 175) — la `श्रेणी` couvre déjà croissance et rétrécissement, la distinction resterait formelle.

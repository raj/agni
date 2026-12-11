# PLAN_P2J — `const if` / `const for`

Item P2 du TODO (ligne 254, métaprogrammation à la spécialisation) :
conditions constantes dont la branche morte n'est ni typée ni générée,
et boucles déroulées à la compilation sur les champs/variantes.

## Décisions

- **D1. `const yadi`.** Préfixe `const` (identifiant contextuel) devant
  `yadi`, en expression comme en instruction. La condition doit être
  évaluable à la compilation (`eval_const_truthy` dans `const_eval` :
  littéraux, arithmétique/comparaisons constantes, constantes globales,
  `मात्रा`/`sizeof`) — sinon erreur dédiée. Seule la branche retenue est
  typée et générée ; la branche morte peut contenir du code invalide
  pour la spécialisation courante (le cas d'usage générique :
  `const yadi (matra(T) > 8) { … }` après monomorphisation).
- **D2. `const prati`.** `const prati nom anu fields(Type) { … }` /
  `variants(Type)` : déroulée par la monomorphisation (subst par
  instanciation, donc après résolution des paramètres de type) en une
  copie du corps par champ/variante, la variable liée à son nom
  (`वाक्यम्` littéral) dans une portée `क्षेत्र`-like par itération.
  `has_generics` couvre les programmes à `const for` pour forcer le
  passage.
- **D3. Résidus.** Après monomorphisation il ne doit rester aucun
  `const` : typeur et codegen refusent un résidu par erreur interne
  (filet de sécurité, pas un chemin nominal).

## Étapes

- [x] Plan (ce commit).
- [x] `const yadi` : AST/parseur, évaluateur partagé, typeur (branche
  morte ignorée), codegen (branche retenue), parcours.
- [x] Fixtures `run/const_if.ag` (branche morte mal typée, `sizeof`,
  générique spécialisé), `fail/` condition non constante ; tests typeur.
- [x] `const prati` : AST/parseur, expansion en monomorphisation
  (`fields`/`variants`, substitution par copie).
- [x] Fixtures `run/const_for.ag` (champs, variantes, générique),
  `fail/` source invalide.
- [x] Docs : référence (contrôle de flux), TODO ligne 254, bilan.

## Bilan

> **Bilan const if/const for (rempli en clôture, commit de base `b8d0a2e`).**
>
> - **Tests** : 307 → 309 (unitaires 282 → 284). **Fixtures ajoutées** : `run/const_if.ag`, `run/const_for.ag`, `fail/const_if_nonconst.ag`, `fail/const_for_bad_source.ag`.
> - **Livré** : `const yadi` (branche morte ni typée ni générée, condition via l'évaluateur de constantes partagé — `sizeof(T)` spécialisé par la monomorphisation, démontré : 42 7 1 0) ; `const prati fields/variants` déroulé à la monomorphisation après substitution, y compris `fields(T)` générique.
> - **Inattendus** : les fonctions non génériques contournent `subst_stmts` dans la monomorphisation — l'expansion devait aussi s'y brancher (corrigé dans l'étape II) ; un `const yadi` en instruction exige le bras de terminaison du parseur dédié au `yadi`.
> - **Reste** : listes de types explicites pour `const for` (seuls champs et variantes livrés).

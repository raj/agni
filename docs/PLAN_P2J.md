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
- [ ] Docs : référence (contrôle de flux), TODO ligne 254, bilan.

## Bilan

> À remplir en clôture.

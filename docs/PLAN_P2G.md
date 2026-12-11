# PLAN_P2G — Visibilité `गुप्त` / `प्रकट`

Item P2 du TODO (ligne 238) : privé/public sur fonctions, structures,
champs et constantes.

## Décisions

- **D1. Syntaxe.** Préfixe `गुप्त`/`gupta` (privé) ou `प्रकट`/`prakata`/`pub`
  (public explicite) devant la déclaration ; absence de marque = public
  (compatibilité totale avec l'existant). Champs : préfixe dans le corps
  de la `रूपम्`. Méthodes : préfixe devant `karyam` dans `साधयति`.
- **D2. Origine.** Chaque déclaration porte `Origin { private, file }`
  (fichier interné + 1 ; 0 = inconnu/synthétique, jamais refusé —
  ASTs fabriqués par les tests). Le parseur estampille depuis le span du
  premier jeton.
- **D3. Sémantique (vague 1).** Privé = **même fichier** : fonctions et
  `extern` appelables, constantes lisibles, structures/enums utilisables
  (init, annotations, variantes), traits applicables — seulement depuis
  le fichier déclarant. **Champs et méthodes privés** : même fichier
  **ou** depuis une méthode de la même structure (encapsulation).
- **D4. Contrôles.** Registres du typeur enrichis des origines
  (`fn_origin`, `const_origin`, `StructTypeInfo.origin` + parallèles par
  champ, `MethodTypeInfo.origin`) ; `FnCtx.file` = fichier du corps en
  cours. `validate_type` reçoit le fichier courant (usages de types
  privés refusés dès les signatures).
- **D5. Hors périmètre.** Bloc d'implémentation entier marqué, visibilité
  des alias de types, granularité par espace de noms (le fichier suffit :
  un espace de noms est déclaré par fichier).

## Étapes

- [x] Plan (ce commit).
- [x] Jetons/AST/parseur (préfixes, estampillage), propagation dans la
  monomorphisation (copie des origines des gabarits).
- [x] Typeur : registres, `check_visible`/`check_field_visible`, sites
  d'appel/init/champ/variante/constante/trait, `validate_type` par fichier.
- [x] Fixtures : `run/visibility.ag` (+ module `vis_lib/`) ;
  `fail/` multi-fichiers (fonction privée, champ privé) ; tests unitaires
  inter-fichiers par fusion de programmes parsés.
- [x] Docs : § modules, annexe mots-clés, TODO ligne 238 ; suite ; bilan.

## Bilan

> **Bilan de la visibilité (rempli en clôture, commit de base `d38b117`).**
>
> - **Tests** : 304 → 305 (unitaires 279 → 280). **Fixtures ajoutées** : `run/visibility.ag` (+ module `vis_lib/secret.ag`), `fail/visibility_private_{fn,field}.ag` (+ module `vis_lib/pub2.ag`).
> - **Livré** : préfixes `गुप्त`/`प्रकट` sur fonctions, méthodes, structures, जाति, traits, constantes, externes et champs ; `Origin { private, file }` estampillé par le parseur et propagé par la monomorphisation ; application aux appels, instanciations, champs, variantes, constantes, traits (conformité) et usages de types (validation par fichier).
> - **Inattendus** : aucun bloquant ; l'injection du fichier courant par `Cell` dans le typeur évite de threader un paramètre dans les ~19 sites de validation.
> - **Reste** : visibilité par espace de noms (aujourd'hui par fichier), blocs d'implémentation marqués, alias de types.

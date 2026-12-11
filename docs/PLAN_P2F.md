# PLAN_P2F — Typage sensible au flux (rétrécissement généralisé)

Item P2 du TODO (ligne 255) : généraliser le rétrécissement `T?` de la
vague 1 (PLAN_P2B) aux champs, à `assert` et aux propagations par copie.

## Décisions

- **D1. Lieux de champs.** Un fait `nonnull` peut porter sur un chemin de
  champs pur (`b.r`, `b.inner.r` — racine variable/`इदम्`, aucun indice) :
  `Env.nonnull_places: HashSet<FieldPath>`, jointures en intersection
  (même discipline ET que `VarInfo.nonnull`). Les lieux avec indice sont
  exclus en vague 1 (leur identité n'est pas stable par chemin).
- **D2. Raffinements.** `refine_null` accepte un lieu pur des deux côtés
  de `== null`/`!= null` (déjà : `यदि`, `यावत्`, `guard`). Ajout :
  `assert(cond)` raffine la suite par la condition vraie
  (`assert(r != null)` prouve `r` non nul après coup).
- **D3. Propagation.** `expr_definitely_nonnull` et `check_deref_usable`
  lisent aussi les lieux prouvés : copie depuis un lieu rétréci
  (`mana q = b.r`, `mana q = r`) hérite la preuve ; passer un lieu
  rétréci à un paramètre `T&` est accepté (`accepts` inchangé).
- **D4. Invalidation.** Un lieu prouvé est retiré quand son contenu peut
  changer sans preuve nouvelle : réaffectation `.=` de la racine,
  assignation complète de la variable racine, appel de méthode sur la
  racine (elle peut muter ses champs). Hors vague 1 (assumé, même
  limite que la garde « vue vivante ») : aliasing au travers d'autres
  références ou arguments `&racine` passés à des fonctions.
- **D5. Hors périmètre.** Rétrécissement dans `परीक्ष` (variantes),
  indices `a[i]`, propositions composées (`&&`/`||`), `guard` déjà fait.

## Étapes

- [x] Plan (ce commit).
- [x] `Env.nonnull_places` + jointure, `pure_place_path`, raffinement
  généralisé, lectures (`check_deref_usable`, `definitely_nonnull`)
  généralisées, invalidations D4, raffinement par `assert`.
- [x] Fixtures : `run/` (champ rétréci par garde/branche, assert, copie),
  `fail/` (champ nu, assert inversé, invalidation perdue).
- [x] Tests unitaires typeur ; docs (référence § Références optionnelles,
  TODO ligne 255) ; suite complète ; bilan.

## Bilan

> **Bilan du typage sensible au flux (rempli en clôture, commit de base `9f4882e`).**
>
> - **Tests** : 303 → 304 (unitaires 278 → 279). **Fixtures ajoutées** : `run/` +2 (`flow_field_narrow`, `flow_invalidate`), `fail/` +3 (champ nu, assert inversé, preuve invalidée) ; `.err` de `opt_ref_field_deref` mis à jour (justification au commit de l'étape I).
> - **Livré** : lieux de champs purs prouvés (`nonnull_places`, jointure en intersection), raffinement généralisé (`यदि`/`यावत्`/`guard`/`assert`), propagation par copie et par `accepts`, invalidation aux mutations de racine (assignation complète, `.=`, méthode).
> - **Inattendus** : bug codegen préexistant corrigé au passage (`null` vers un désigné structuré `Pt?`) ; le mot `assert` latin n'existe pas en Agni (seuls `निश्चयम्`/`nishchayam`).
> - **Reste** : indices, `परीक्ष`, propositions composées, aliasing inter-références.

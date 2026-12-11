# PLAN_P2H — Valeurs par défaut des champs de `रूपम्`

Item P2 du TODO (ligne 239, volet « valeurs par défaut » des compléments
`रूपम्`) : `champ: Type = expr` dans une déclaration de structure,
instanciations partielles complétées par les défauts.

## Décisions

- **D1. Syntaxe.** Dans le corps d'une `रूपम्` : `nom: Type = expr`
  (séparateurs virgule/point-virgule inchangés). Le défaut est une
  expression ordinaire, évaluée **au site d'instanciation**, dans
  l'environnement de l'appelant (constantes globales, fonctions,
  locales visibles là-bas — comme Rust).
- **D2. Typage.** Le défaut est vérifié à chaque site d'instanciation
  contre le type du champ (`check_expr_as` + `accepts`, provenance
  jointe comme un champ fourni). Un champ omis **sans** défaut reste
  l'erreur existante « champ(s) manquant(s) » (qui ne liste alors que
  les champs sans défaut). Pas de vérification autonome à la déclaration
  (l'expression peut dépendre du site).
- **D3. Codegen.** L'instanciation met la structure à zéro si un champ
  manque (existant), stocke les champs fournis dans l'ordre du source,
  puis génère les défauts des champs omis dans l'ordre de déclaration.
- **D4. Limites vague 1.** Tâches `असमकालिक` interdites dans un défaut
  (la jointure structurée ne les verrait pas) ; les défauts des
  structures génériques sont substitués à la monomorphisation
  (`subst_expr`), types comme expressions.

## Étapes

- [x] Plan (ce commit).
- [x] AST (`StructField.default`), parseur, résolution des défauts
  (contexte du namespace de la structure), monomorphisation.
- [x] Typeur : registre (`StructTypeInfo.defaults`), instanciation
  partielle + vérification des défauts au site, refus async.
- [x] Codegen : défauts dans `StructInfo`, génération après les champs
  fournis.
- [x] Fixtures : `run/struct_defaults.ag` (partiel, complet, défaut
  appelant une fonction/une constante, ordre), `fail/` (manquant sans
  défaut, type de défaut inexact).
- [x] Docs : § Structures, TODO ligne 239 (volet défauts), bilan.

## Bilan

> **Bilan des valeurs par défaut (rempli en clôture, commit de base `ada00b3`).**
>
> - **Tests** : 305 → 306 (unitaires 280 → 281). **Fixtures ajoutées** : `run/struct_defaults.ag`, `fail/struct_default_{missing,type}.ag`.
> - **Livré** : `champ: Type = expr`, complétion aux instanciations partielles (vérification du défaut contre le champ au site, provenance jointe), résolution dans le namespace de la structure, substitution à la monomorphisation (défaut générique `Boite<T>` exercé en fixture).
> - **Inattendus** : bug de résolution masqué par un placeholder `इदम्` (écriture dans l'ancienne boîte détachée) — corrigé et couvert par le test de type de défaut.
> - **Reste** : tâches dans les défauts (refusées en vague 1), alignement explicite (P3, inchangé).

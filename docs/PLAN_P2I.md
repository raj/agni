# PLAN_P2I — UFCS (*Uniform Function Call Syntax*)

Item P2 du TODO (ligne 240) : résoudre `x.f(a)` vers `f(x, a)` dans
l'espace de noms du type receveur quand aucune méthode `f` de la
structure n'existe.

## Décisions

- **D1. Portée.** Receveurs `रूपम्`/`जाति` (valeur ou au travers d'une
  référence transparente). Les méthodes intégrées des tableaux
  (`len`, `push`, shrink, `cap`) gardent la priorité et ne sont pas
  affectées. Une vraie méthode de la structure **gagne toujours** sur
  une fonction UFCS de même nom.
- **D2. Résolution.** Clé candidate : `qname(namespace_du_type, nom)`
  dans le registre des fonctions (externes comprises). Le premier
  paramètre de la fonction doit accepter le receveur (`accepts`, plage
  de rétrécissement comprise) ; les autres arguments sont vérifiés
  comme un appel ordinaire (résumé `Func`, `check_leaky_call`).
- **D3. Sémantique de valeur.** Le receveur est passé comme un argument
  ordinaire : par valeur (copie) pour un paramètre `T`, par pointeur
  pour un `T&` — les mutations via `T&` sont visibles, via `T` non.
  Sur une référence constante, l'UFCS reste refusée comme les méthodes
  (la garde existante s'applique avant le repli).
- **D4. Erreurs.** Ni méthode ni fonction candidate :
  « Méthode inconnue » inchangée. Candidate présente mais receveur
  incompatible : erreur dédiée nommant l'UFCS et les deux types.

## Étapes

- [x] Plan (ce commit).
- [x] Typeur : repli UFCS dans le bras `Custom` de `check_method_call`
  (vue du type du receveur avant déréférencement pour les `T&`).
- [x] Codegen : même résolution dans le bras `MethodCall`
  (receveur généré une seule fois, paramètres `[receveur] + args`).
- [x] Fixtures : `run/ufcs.ag` (+ module `ufcs_lib/geo.ag` : fonction
  valeur, fonction `T&` mutante, précédence méthode), `fail/` receveur
  incompatible ; tests unitaires typeur.
- [x] Docs : § méthodes, TODO ligne 240, bilan.

## Bilan

> **Bilan UFCS (rempli en clôture, commit de base `bcfdd51`).**
>
> - **Tests** : 306 → 307 (unitaires 281 → 282). **Fixtures ajoutées** : `run/ufcs.ag` (+ module `ufcs_lib/geo.ag`), `fail/ufcs_receiver_type.ag`.
> - **Livré** : repli UFCS au typeur (candidate `qname(ns_du_type, nom)`, receveur vérifié par `accepts` + emprunt de place vers `T&`, résumé `Func`/`check_leaky_call` ordinaires) et au codegen (receveur généré une seule fois, appel direct) ; précédence des méthodes vérifiée en fixture (`p.double()` = 6, pas le 999 de la fonction).
> - **Inattendus** : aucun. La garde `const T&` existante refuse aussi l'UFCS sur receveur constant (assumé, D3).
> - **Reste** : receveurs scalaires/tableaux hors méthodes intégrées (non couverts en vague 1).

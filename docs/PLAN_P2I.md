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

- [ ] Plan (ce commit).
- [ ] Typeur : repli UFCS dans le bras `Custom` de `check_method_call`
  (vue du type du receveur avant déréférencement pour les `T&`).
- [ ] Codegen : même résolution dans le bras `MethodCall`
  (receveur généré une seule fois, paramètres `[receveur] + args`).
- [ ] Fixtures : `run/ufcs.ag` (+ module `ufcs_lib/geo.ag` : fonction
  valeur, fonction `T&` mutante, précédence méthode), `fail/` receveur
  incompatible ; tests unitaires typeur.
- [ ] Docs : § méthodes, TODO ligne 240, bilan.

## Bilan

> À remplir en clôture.

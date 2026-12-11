# PLAN_P2X — `Dictionary<V>` stdlib (clés entières, tranche limitée)

Item P2 du TODO (ligne 339) : `dictionary<K, V>` sans tas,
`update`/`lookup`/`remove`/itération. Tranche limitée : **clés
`purnanka`**, valeurs génériques `V` — les clés en tranches `u8[:]`
(zéro-copie) et la généricité complète sur `K` restent hors vague
(pas d'égalité générique pour `K` arbitraire dans le langage).

## Décisions

- **D1. Module.** `std/dictionnaire.ag`, importé par `std/mula.ag` ;
  réutilise `Option<V>` de `std/vikalpa.ag`. API latine (comme les
  méthodes latines de `vikalpa.ag`) : `dictionary_new<V>()`,
  méthodes `update`/`lookup`/`remove`/`contains_key`/`len`/
  `dairghyam`/`capacity`/`clear`/`keys` sur `Dictionary<V>`.
- **D2. Structure.** Adressage ouvert linéaire, capacité puissance
  de deux (min 8), tableaux parallèles `cles`/`vals`/`etats`
  (`T[>..<]`, états 0 vide / 1 plein / 2 tombe), croissance ×2 au
  chargement > 70 % par réinsertion. Hachage u64 (multiplications
  déguisées constantes + xor-shift, arithmétique non signée —
  pas de débordement signé en mode debug).
- **D3. Sémantique.** `lookup` rend `Option<V>` (`Option::shunyam`
  si absent) ; `remove` laisse un tombeau et rend si la clé
  existait ; `keys()` rend les clés occupées (ordre indéfini) ;
  `clear()` vide en gardant la capacité. Aucun `malloc` : tout
  vit sur les piles de données via les tableaux existants.
- **D4. Borne de vague.** Pas de clés tranches `u8[:]` ni de `K`
  générique, pas d'itérateur objet (boucle sur `keys()`), pas de
  `merge`/`get_or_insert` en vague 1.

## Étapes

- [ ] Plan (ce commit).
- [x] `std/dictionnaire.ag` : type, constructeur, hachage, méthodes ;
  import dans `std/mula.ag`.
- [x] Fixture `run/dictionary.ag` (insertions, écrasement, lookup
  manquant, remove + réinsertion sur tombeau, croissance au-delà
  du chargement initial, clear, clés itérées en somme) vérifiée
  `-O0`/`-O2` par le harnais e2e.
- [x] Docs : § stdlib de la référence, TODO ligne 339 annotée
  tranche limitée, bilan.

## Bilan

> **Bilan Dictionary (rempli en clôture, commit de base `2d3591b`).**
>
> - **Tests unitaires** : 305 inchangé (module Agni pur, pas de code Rust nouveau hors les deux correctifs) ; suite e2e/cli/API verte. **Fixture ajoutée** : `run/dictionary.ag`.
> - **Livré** : `std/dictionnaire.ag` — `Dictionary<V>` clés purnanka, adressage ouvert, tombeaux, croissance x2 en place au-delà de 70 %, `lookup -> Option<V>`, `keys()` ; importé par `mula.ag`.
> - **Inattendus (correctifs compilateur)** : (1) les méthodes de structure nommées `clear`/`pop`/`push` étaient interceptées par le dispatch tableau du codegen — corrigé par type statique du receveur sans double évaluation ; (2) la promotion d'un élément `श्रेणी` nul (slot creux d'un tableau clairsemé) paniquait dans les helpers de clone — NULL renvoyé tel quel (clone_array/dyn/varint) ; (3) les locales `T[>..<]` déclarées dans une branche non exécutée de `update` perturbaient la restauration de pile — croissance réécrite en réinsertion en place sans tableau local.
> - **Reste** : clés en tranches `u8[:]` zéro-copie et `K` générique (ligne 339 non cochée, annotée).

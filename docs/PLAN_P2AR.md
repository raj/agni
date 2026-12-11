# PLAN_P2AR — Clés `u8[:]` pour le dictionnaire stdlib

Reste de l'item TODO ligne 339 après P2X (`Dictionary<V>` à clés
`purnanka`) : les clés en tranches `u8[:]` **zéro-copie** —
la clé rangée est la vue (pointeur, longueur) de l'appelant ;
elle doit rester valide tant que l'entrée vit.

## Décisions

- **D1. Type compagnon.** `DictionaryStr<V>` dans
  `std/dictionnaire.ag` : tableaux parallèles `cles:
  `vakyam[>..<]` (copies des clés à l'insertion — voir D3), `vals:
  V[>..<]`, `etats`, même adressage ouvert,
  croissance ×2 en place et tombeaux que `Dictionary<V>`.
- **D2. API.** `dictionary_str_new<V>()`, méthodes `update(key:
  u8[:], v)`, `lookup(key) -> Option<V>`, `remove`, `contains_key`,
  `set`, `len`/`dairghyam`, `capacity`, `clear`, `keys() ->
  shreni[vakyam]` (copies des clés, indépendantes des vues).
  Hachage FNV-1a 64 sur les octets ; égalité par `vakya_tulana`.
- **D3. Borne.** Pas de `K` générique arbitraire (égalité non
  définie en général). L'API prend des tranches `u8[:]` zéro-copie
  à l'appel, mais le rangement stocke une **copie** de la clé : une
  structure contenant des vues ne peut pas être rendue par un
  constructeur (échappement), et les vues de l'appelant pourraient
  mourir avant les entrées.

## Étapes

- [ ] Plan (ce commit).
- [x] `std/dictionnaire.ag` : `DictionaryStr<V>` complet.
- [x] Fixture `run/dictionary_str.ag` (clés chaînes, écrasement,
  absence, suppression/réinsertion, croissance, `keys()`).
- [ ] Docs : § stdlib, TODO ligne 339 cochée, bilan.

## Bilan

> À remplir en clôture.

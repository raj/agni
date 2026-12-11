# PLAN_P2AQ — Files typées `queue<T>` (Phase 4)

Item P2 du TODO (ligne 300) : **files typées génériques
(`नाडी<T>` / `queue<T>`)** — transporter toute valeur plate `T`
par `memcpy` thread-safe, avec `try_recv` non-bloquant et
fermeture explicite. Le canal historique `नाडी` (i64) reste inchangé.

## Décisions

- **D1. Type.** `Type::Queue(elem)` écrit `नाडी[T]` / `queue[T]`
  (suffixe `<...>` après le mot-clé canal), poignée opaque `i8*`
  comme `नाडी`. Résolution/monomorphisation : l'élément suit les
  types existants (validation, substitution, `type_key`).
- **D2. API builtins.** `queue_new<T>(cap) -> queue[T]`,
  `queue_send(q, v) -> shunyam` (bloquant, `memcpy` de
  `sizeof(T)` octets depuis un temporaire), `queue_recv(q,
  default) -> T` (bloquant ; défaut si fermée et vide),
  `queue_try_recv(q, default) -> (T, satyam)` (non-bloquant),
  `queue_close(q)`, `queue_len(q)`, `queue_capacity(q)`.
  Les types d'éléments sont explicites (`queue_new<T>`) ou
  déduits du canal — pas d'inférence depuis une valeur.
- **D3. Runtime.** File d'octets générique (`agni_tqueue_*`) :
  tampon circulaire `cap × elem_size`, mutex/conditions comme le
  canal i64 existant, fermeture réveillant les receveurs
  (`recv` rend le défaut), envoi sur file fermée = panic.
- **D4. Borne.** Valeurs plates uniquement par construction
  (les poignées `श्रेणी` échangées sont partagées, pas copiées —
  même sémantique que le canal i64 pour les pointeurs) ; pas de
  sélection/`select`, pas de fermeture par abandon de portée.

## Étapes

- [ ] Plan (ce commit).
- [ ] Type `Queue` : AST/affichage, layout poignée 8, parseur
  `नाडी<…>`, résolution, monomorphisation, validation.
- [ ] Runtime C : `agni_tqueue_new/send/recv/try_recv/close/len/
  capacity`.
- [ ] Typeur : builtins `queue_*` (nouveau/typed via type_args,
  send/recv spécialisés sur le canal), codegen (temporaires
  typés, tuple try_recv).
- [ ] Fixture `run/typed_queue.ag` (producteur/consommateur par
  tâche sur `queue[purnanka]`, struct plate, try_recv vide,
  fermeture puis défaut, len/capacity).
- [ ] Docs : § Concurrence, TODO ligne 300 cochée, bilan.

## Bilan

> À remplir en clôture.

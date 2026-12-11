# PLAN_P2W — Scalaire `varint` et encodage LEB128 explicite

Reste de l'item P2 du TODO (ligne 212) : après `u8[varint]`
(P2 vague T, longueurs encodées), le **type scalaire `varint`**
lui-même, avec encodage/décodage LEB128 explicites vers les octets.

## Décisions

- **D1. Type.** `IntKind::Varint` : entier **non signé** 64 bits en
  valeur (arithmétique, comparaisons, casts `as`/`as!` comme les
  autres largeurs ; littéraux jusqu'à $2^{64}-1$). Nom de source
  `varint`, largeur LLVM `i64`.
- **D2. Stockage (vague 1 assumée).** En registre/variable/champ,
  un `varint` occupe 8 octets comme un `u64` — la compacité
  LEB128 s'obtient par encodage explicite (D3) ; le stockage
  compact en ligne des éléments/champs reste P3 (ligne 245, déjà
  couvert pour les longueurs par `u8[varint]`). `sizeof` = 8.
- **D3. Builtins.** `varint_encodage(v: varint) -> shreni[u8]`
  (LEB128 non signé, 1 à 10 octets, nouvellement alloué) ;
  `varint_decodage(b: famille u8) -> (varint, purnanka)` décode le
  préfixe et rend `(valeur, octets_consommés)` — consommés = 0 si
  l'entrée est tronquée ou déborde (>10 octets / valeur > 2^64-1),
  valeur alors 0. Runtime : `agni_varint_encode`,
  `agni_varint_decode_bytes`.
- **D4. Borne de vague.** Pas de LEB128 signé/zigzag, pas de
  paramètre d'offset au décodage (trancher le reste par
  `b[consommés..]` côté utilisateur), pas de stockage compact
  des éléments `shreni[varint]` (créneaux de 8 octets comme
  `u64` en vague 1).

## Étapes

- [ ] Plan (ce commit).
- [x] `IntKind::Varint` : `ty.rs` (bits, nom, signe, `from_name`,
  `ALL`), parseur (nom reconnu), affichage de type.
- [x] Runtime C : encode/decode LEB128 validés ; déclarations LLVM.
- [x] Typeur : builtins `varint_encodage`/`varint_decodage`
  (signatures, retours multiples pour le décodage).
- [x] Codegen : appels aux helpers, tuple `(valeur, consommés)`
  matérialisé pour la déconstruction.
- [x] Fixtures : `run/varint_scalar.ag` (aller-retour frontières
  0/127/128/300/16384/2^64-1, tronqué → 0 consommé, arithmétique
  et cast), `fail/` (argument purnanka sans cast) ; tests
  unitaires typeur.
- [x] Docs : § types scalaires, TODO ligne 212 cochée (stockage
  compact renvoyé à la ligne 245 déjà ouverte), bilan.

## Bilan

> **Bilan scalaire varint (rempli en clôture, commit de base `ff74af7`).**
>
> - **Tests unitaires** : 304 → 305 (+ le test parseur existant sur `IntKind::ALL` couvre le nom `varint`). **Fixtures ajoutées** : `run/varint_scalar.ag`, `fail/varint_encode_wrongtype.ag`.
> - **Livré** : `IntKind::Varint` partout où les autres largeurs passent (parseur via `from_name`/`ALL`, monomorphisation via `name()`), arithmétique non signée 64 bits, `varint_encodage`/`varint_decodage` (valeur + consommés, 0 si tronqué/débordant) en runtime validé.
> - **Inattendus** : la déconstruction attend une valeur agrégat (`insertvalue`) et non un pointeur d'alloca — corrigé avant fixture ; `parivartaya(127)` infère `f64` (swap numérique), le cast `as varint` est la voie d'entrée normale avec les littéraux.
> - **Reste** : stockage compact des éléments/champs `varint` (ligne 245, P3), LEB128 signé non livré.

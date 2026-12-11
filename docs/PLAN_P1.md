# 🧭 Plan d'implémentation — P1, socle du langage

Plan d'exécution du niveau **P1** de [`TODO.md`](../TODO.md) : les onze chantiers « dans cet ordre » et les gains rapides. Il prend la suite de [`PLAN_P0.md`](PLAN_P0.md), dont il réutilise les règles : chaque étape se termine par `cargo test` vert, avec tests, exemples et documentation dans le même commit.

Règle commune : à chaque étape, on relit ce qui précède. Une étape ne démarre pas si la précédente n'est pas commitée et verte.

## Vue d'ensemble

L'ordre du TODO est respecté, avec deux regroupements. Les gains rapides sont livrés en deux lots, en tête et au milieu. Les quatre chantiers du modèle mémoire (7 à 11) sont **conçus ensemble** et livrés par étapes : les faire un par un sans vue d'ensemble imposerait de refaire deux fois la représentation des tableaux.

| # | Étape | Taille | Dépend de | Livrables |
| :--- | :--- | :--- | :--- | :--- |
| 1 | Gains rapides, lot 1 | M | — | littéraux, `!`, `agnic run -- args`, `agnic toolchain` |
| 2 | Langage à expressions | L | — | `यदि`, `परीक्ष`, blocs |
| 3 | `for`, intervalles, motifs sur scalaires | M | 2 | boucle `प्रति` |
| 4 | Retours multiples | M | 2 | `-> T1, T2`, déconstruction |
| 5 | Gains rapides, lot 2 | M | 2 | `const`, `type`, `assert`, `sizeof`, assignations composées, suggestions |
| 6 | Espaces de noms | L | — | `namespace`, `ns::` |
| 7 | Éléments à leur taille réelle | L | 2 | fin des créneaux de 8 octets |
| 8 | Piles multiples et famille de tableaux | XL | 7 | `T[k]`, `T[>..]`, `योजय` en O(1) |
| 9 | Références | XL | 8 | `T&`, `const T&`, `.=`, `.==` |
| 10 | Tranches | L | 9 | `T[:]`, `arr[a..b]` |
| 11 | Chaînes sur `u8` | L | 8, 10 | `u8[>..]`, `u8[]`, `const u8[:]` |
| 12 | Généricité | XL | 2, 5 | `<T>`, monomorphisation, `जाति<T>` |
| 13 | Clôture | S | 1 à 12 | promotion des `रूपम्` à champs Data Stack, variables non initialisées |

Tailles, seul et en ordre de grandre : S une demi-journée, M un à deux jours, L trois à cinq jours, XL une à deux semaines ou plus.

## Décisions à prendre

Les mots-clés nouveaux sont bilingues, comme les autres. Les noms sanskrits ci-dessous sont des **propositions** : ils tiennent en une ligne de `src/lexer.rs`, et se changent tant que la documentation n'est pas écrite. Aucun n'est déjà utilisé comme identifiant dans le dépôt.

| Décision | Recommandation | Alternative et conséquence |
| :--- | :--- | :--- |
| N1. Mots-clés de la boucle | `प्रति` / `prati` pour `for`, `अनु` / `anu` pour `in` : `प्रति i अनु 0..n { }` | Tout autre couple. `prati` (pour, chaque) et `anu` (le long de) se lisent « pour i le long de 0..n ». |
| N2. Valeur d'un bloc | La dernière expression d'un bloc en est la valeur **si elle n'a pas de terminateur** : `{ … ; a + 1 }`. Un `;` ou un danda en fait une instruction, et le bloc n'a pas de valeur. | Une syntaxe explicite (`प्रतिगच्छ` dans le bloc). Elle impose un mot-clé là où Goose n'en a pas. |
| N3. `यदि` sans `अन्यथा` | Sans valeur. Comme instruction, c'est permis ; là où une valeur est attendue, erreur de typage. | Donner le type de la branche « alors ». Il faudrait alors une valeur par défaut par type. |
| N4. Formes de la boucle | `for i in a..b`, `a..=b`, `for i in n` (soit `0..n`), et `for x in tableau` (par valeur). La variable de boucle est une `मान` : immuable, limitée au corps. | Refuser `for i in n`. Goose l'accepte. |
| N5. Retours multiples | Deux types ou plus : `-> T1, T2`. Déconstruction `मान a, b = f() ;`, `_` pour ignorer, nombre exact. | Une seule valeur de retour, et des tuples. C'est la même chose à la syntaxe près. |
| N6. Types d'un retour multiple | Scalaires, `रूपम्` et `जाति`. Une `श्रेणी` ou un `वाक्यम्` est refusé tant que l'étape 8 n'est pas faite. | Les admettre tout de suite. La promotion au retour d'une `श्रेणी` copie vers la pile de l'appelant : en généraliser la logique à plusieurs valeurs avant le nouveau modèle mémoire serait jeté. |
| N7. Autres mots-clés | `नित्यम्` / `nityam` (`const`), `प्रकार` / `prakara` (`type`), `नामस्थानम्` / `namasthanam` (`namespace`), `निश्चयम्` / `nishchayam` (`assert`), `मात्रा` / `matra` (`sizeof`), `विस्थापनम्` / `visthapanam` (`offsetof`) | `assert`, `sizeof` et `offsetof` latins seuls, comme les noms d'entiers `i8`…`u64`. |
| N8. Espaces de noms | **Sans rupture** : un fichier sans `namespace` déclare dans l'espace global, comme aujourd'hui. Un import ne met aucun nom à portée ; on qualifie (`io::path`, `::mukhyam`). | Rendre `namespace` obligatoire. Tous les exemples et la stdlib seraient à réécrire. |
| N9. Alignement des `रूपम्` | **Alignement naturel de LLVM**, au moins jusqu'aux tranches et à la sérialisation. | Compresser sans bourrage comme Goose (sa spécification, §3.2). Il faudra alors des accès non alignés partout. C'est la décision D6 de `PLAN_P0.md`. |
| N10. Paramètres génériques | `<T>` explicites, et paramètre non typé = générique, comme Goose. `जाति<T>` fournit `Option` et `Result`. | `<T>` seuls. |
| D5. Sémantique de `%` | **Décidé** : le reste est tronquant, comme C et le comportement actuel (`-7 % 3` vaut `-1`). Les variantes euclidiennes (`div_euclid`, `rem`) seront des fonctions explicites en P2. | Un modulo euclidien global, qui changerait silencieusement le résultat des programmes existants. |

## État de départ

Relevé sur le commit `705dcaf`, à la fin de P0.

- `cargo test` : **203 tests verts** (182 unitaires, 8 CLI, 8 E2E, 5 API), plus 76 programmes dans `tests/programs/`.
- L'AST porte des positions ; toutes les passes rendent un `Diag`.
- Les règles de typage numérique sont dans `src/ty.rs`, partagées par le typechecker et le codegen.
- **Tous les `यदि` et tous les bras de `परीक्ष` du dépôt utilisent des accolades.** Il n'y a pas de `अन्यथा` suivi d'autre chose qu'un bloc, pas de chaîne `अन्यथा यदि`.
- **Pousser un `रूपम्` dans une `श्रेणी` est quadratique** : la copie du littéral passe au-dessus du tableau, qui est recopié à chaque `योजय`. L'étape 7 le corrige.
- Aucune variable ne peut être non initialisée : toute déclaration impose une valeur.

---

## Mouvement A — le langage, sur le modèle mémoire actuel

## Étape 1 — Gains rapides, lot 1

**Objectif.** Ce qui tient en un lexer, une option de ligne de commande ou un opérateur, sans toucher à l'AST.

- [x] Littéraux entiers hexadécimaux `0xFF`, `0X…`.
- [x] Séparateurs `_` entre deux chiffres d'un même bloc : `1_000_000`, `0xFF_AA`. `1__0`, `1_`, `0x_1` sont des erreurs.
- [x] Échappements `\xNN` (deux chiffres hexadécimaux) et `\'` dans les chaînes.
- [x] Littéraux caractère `'a'`, `'\n'`, `'\x1B'` : une constante entière, la valeur de l'octet.
- [x] `!` logique, sur un booléen.
- [x] `agnic run prog.ag -- arg1 arg2` : les arguments vont au programme.
- [x] Primitive `args() -> श्रेणी[वाक्यम्]` : le chemin du programme puis ses arguments.
- [x] `agnic toolchain` : les outils trouvés (`llc`, `gcc`), le répertoire de la stdlib, les versions.

**Pièges**

- Le préfixe hex n'existe qu'en chiffres ASCII ; les chiffres sanskrits restent décimaux.
- `as!` est déjà un jeton. Un `!` seul devient un opérateur : vérifier qu'aucun code ne l'utilise comme identifiant (aucune occurrence dans le dépôt).
- Les chiffres sanskrits dans un littéral caractère n'ont pas de sens : `'a'` contient un seul caractère, ou une séquence d'échappement.

**Critères d'acceptation.** `0xFF`, `0xff_aa`, `1_000_000` se lisent ; `mana c = 'A' ;` vaut 65 ; `"\x41\142"` vaut `"Ab"` ; `!satyam` vaut `मिथ्या` ; un programme affiche ses arguments ; `agnic toolchain` affiche un chemin pour `llc` et `gcc`.

## Étape 2 — Langage à expressions

**Objectif.** `यदि … अन्यथा`, `परीक्ष` et un bloc `{ … }` sont des expressions qui rendent une valeur typée : `मान x = यदि (a > b) { a } अन्यथा { b } ;`.

**Conception**

- Trois natures d'expression nouvelles : `If { cond, then, else }`, `Match { scrutinee, arms }`, `Block(stmts)`. Les instructions `If` et `Match` disparaissent : `यदि (c) { … }` en position d'instruction devient une expression de type `शून्यम्`.
- Un bloc a pour valeur sa dernière expression si elle n'a pas de terminateur (N2). Sinon il n'a pas de valeur : `शून्यम्`.
- **Bras divergent.** Un bloc qui se termine toujours par `प्रतिगच्छ`, `त्यज` ou `पुनः` ne rend rien. L'analyse existe déjà (`block_terminates`) : le type d'un `यदि` est celui de son unique bras qui rend une valeur ; si les deux divergent, le `यदि` diverge ; s'ils rendent tous deux une valeur, elle doit être du même type, ou convertible vers celui du premier.
- Les instructions d'un bloc en expression vivent dans **leur propre portée de variables**, comme `क्षेत्र`, mais **sans** libération de la Data Stack : ce qui est alloué dedans survit au bloc, comme dans le corps de la fonction.
- L'analyse d'échappement s'applique à la valeur du bloc comme à n'importe quelle expression : sa provenance est celle de sa dernière expression.

**Étapes**

1. [x] AST et parser : `parse_block_expression`, `यदि` et `परीक्ष` en position d'expression, la dernière expression sans terminateur.
2. [x] Typechecker : type et divergence d'un bloc ; bras d'un `यदि` et d'un `परीक्ष` ; portée des variables du bloc.
3. [x] Codegen : valeur du résultat par `alloca` hoisté, stockée dans chaque branche et chargée à la jonction ; rien à stocker pour un bras divergent.
4. [x] `अन्यथा यदि` : la chaîne, sans imbrication visuelle.
5. [x] Tests : unitaires (parser, typage, IR), fixtures `run` et `fail`, exemple bilingue.
6. [x] Documentation : `docs/reference.html`, `README.md`, grammaire VS Code.

**Pièges**

- Un `यदि` dont les deux bras divergent n'a pas de bloc de jonction réel : la suite du code est inatteignable. La jonction est quand même émise (vide) et une valeur factice `0` de type `शून्यम्` est rendue ; le typeur a déjà marqué le chemin comme divergent.
- `त्यज` et `पुनः` restent interdits dans un `परीक्ष` (règle actuelle, gardée).
- Les tests unitaires construisaient des `StatementKind::If` et `Match` : réécrits sur `ExprKind::{Block, If, Match}`.

**Critères d'acceptation.** `मान m = यदि (a > b) { a } अन्यथा { b } ;` type et s'exécute ; `परीक्ष` rend la valeur du bras pris ; un bloc de plusieurs instructions rend sa dernière expression ; un `यदि` sans `अन्यथा` utilisé comme valeur est refusé, avec la position du `यदि` ; un bras qui `प्रतिगच्छ` n'empêche pas l'autre de donner le type ; tout le dépôt existant compile à l'identique.

## Étape 3 — `for`, intervalles, motifs sur scalaires

**Objectif.** `प्रति i अनु 0..n { }`, `अनु a..=b`, `अनु n`, `अनु tableau`. Et dans `परीक्ष`, des motifs sur des scalaires, des plages et des alternatives.

**Conception**

- Un intervalle `a..b` ou `a..=b` est une expression sans type propre, acceptée dans l'en-tête de la boucle, entre crochets d'un index (étape 10) et dans un motif.
- La variable de boucle est immuable et limitée au corps (N4). `त्यज` et `पुनः` y fonctionnent.
- `for x in tableau` recopie chaque élément dans `x`. Pour une `श्रेणी` de `रूपम्`, c'est une copie par tour : le dire dans la documentation ; les tranches (étape 10) apporteront le parcours par référence.
- `परीक्ष` sur un entier : motifs `1`, `a..b`, `A | B`, `_`. `परीक्ष` sur un enum gagne `A | B`.

**Étapes**

1. [x] Jetons et parser : `प्रति`, `अनु`, `..`, `..=`.
2. [x] Typechecker : types de l'intervalle, de la variable de boucle, exhaustivité d'un `परीक्ष` sur scalaires.
3. [x] Codegen.
4. [x] Tests, fixtures, exemple bilingue, documentation.

**Critères d'acceptation.** `प्रति i अनु 0..5 { }` passe 5 fois ; `0..=5`, 6 fois ; la variable de boucle vaut le bon `u8` quand l'intervalle est sur des `u8` ; `परीक्ष n { 0 => …, 1..10 => …, 11 | 12 => …, _ => … }` type et s'exécute.

## Étape 4 — Retours multiples

**Objectif.** `-> T1, T2` et `मान q, ok = divise(a, b) ;`.

**Conception.** Une fonction à plusieurs retours rend un agrégat LLVM `{ T1, T2 }`. La déconstruction extrait chaque champ. `_` ignore une valeur. Le nombre de noms doit être exact. La fraîcheur et l'échappement se calculent champ par champ.

**Étapes**

1. [x] AST et parser : liste de types de retour, déconstruction.
2. [x] Typechecker.
3. [x] Codegen.
4. [x] Tests, fixtures, exemple, documentation.

**Pièges**

- `mukhyam` garde un seul type de retour.
- Une poignée `प्रतिज्ञा` rend toujours un `i64`.
- Les primitives gardent une seule valeur de retour jusqu'à la stdlib.

**Critères d'acceptation.** `mana q, r = divmod(17, 5) ;` donne 3 et 2 ; un mauvais nombre de noms est refusé ; `_` ignore ; une `श्रेणी` dans un retour multiple est refusée avec un message qui renvoie à l'étape 8 (N6).

## Étape 5 — Gains rapides, lot 2

- [x] `नित्यम्` / `const` : constante globale à valeur constante, évaluée à la compilation (littéraux, arithmétique, casts). Type déductible.
- [x] `प्रकार Nom = T` / `type` : alias de type.
- [x] `assert(cond)` : avorte avec la position si la condition est fausse ; les prédicats serviront à l'élimination des bornes (P3).
- [x] `sizeof(T)`, `offsetof(T, champ)` : constantes, sur la taille que donne LLVM (N9).
- [x] Assignations composées `+=`, `-=`, `*=`, `/=`, `%=`, `&=`, `|=`, `^=`, `<<=`, `>>=` ; `++` et `--` en instruction.
- [x] « Vouliez-vous dire… » sur un identifiant inconnu : distance d'édition contre les variables en portée, les fonctions et les mots-clés des deux écritures.

**Pièges**

- `++` sur un `u8` à 255 avorte en `--debug`, comme `+ 1`.
- Une assignation composée réévalue-t-elle la destination ? Une seule fois : `a[i()] += 1` lit l'index une fois. La documenter.
- Les mots-clés nouveaux (`prati`, `nityam`, …) ne sont utilisés nulle part dans le dépôt ; les ajouter à la grammaire VS Code.

**Bilan étape 5.** Fait.
- `नित्यम्` / `const` : constantes globales à valeur constante, évaluées à la compilation (littéraux, arithmétique, casts, `मात्रा` / `विस्थापनम्`), type déductible. Émises comme globales LLVM `@agni_c.<nom> = constant …`, substituées à l'usage.
- `प्रकार` / `type` : alias de types, avec détection des cycles et résolution récursive (typechecker + codegen).
- `निश्चयम्` / `assert` : instruction d'assertion avec panique runtime et position source ; condition évaluable en vérité (`सत्यम` ou entier).
- `मात्रा` / `sizeof` et `विस्थापनम्` / `offsetof` : constantes de compilation de type `पूर्णाङ्कः`, disposition naturelle (N9) avec padding des champs, `जाति` = 16 octets.
- Assignations composées `+=`…`>>=` et `++`/`--` : lecture-modification-écriture sur variable / champ / élément de `श्रेणी`, avec vérification de mutabilité et de type numérique.
- Suggestions « Voulez-vous dire… » : distance d'édition (≤ 2) contre les variables en portée, les fonctions et les mots-clés, sur les identifiants inconnus.
Tests : 9 tests unitaires typechecker, 7 fixtures e2e (3 run + 4 fail), `cargo test` vert (214 unit + 10 CLI + 8 e2e + 5 lib_api), fmt/clippy propres.

## Étape 6 — Espaces de noms

**Objectif.** `namespace image;` / `नामस्थानम् image ;` en tête d'un fichier isole ses déclarations. `image::Pixel`, `::mukhyam`.

**Conception** (N8)

- Sans rupture : un fichier sans `namespace` déclare dans l'espace global. Les exemples et la stdlib actuels ne changent pas.
- Un import charge le fichier ; il ne met aucun nom à portée. Un nom non qualifié se résout dans l'espace courant, puis dans l'espace global, puis parmi les primitives.
- Chaque déclaration porte son espace ; un type se qualifie partout où un type s'écrit. Les symboles LLVM sont préfixés par l'espace.
- Collision de deux déclarations de même nom dans un même espace : erreur.

**Étapes**

1. [x] AST : espace sur les fonctions, structures, enums, traits et impls ; `::` dans les identifiants et les types.
2. [x] Parser.
3. [x] Typechecker : résolution.
4. [x] Codegen : symboles.
5. [x] Tests, exemple, documentation.

**Critères d'acceptation.** Deux fichiers déclarent `donnee::lire` et `reseau::lire` ; un troisième appelle l'un et l'autre ; un nom global reste joignable par `::nom` ; deux homonymes dans un même espace sont refusés ; tout le dépôt existant compile sans changement.

**Bilan étape 6.** Fait.
- `namespace image;` / `नामस्थानम् image ;` en tête de fichier isole ses déclarations.
- Chaque déclaration porte son espace ; un nom non qualifié se résout dans l'espace courant, puis global, puis builtins.
- `मुख्यम्` / `main` reste dans l'espace global (joignable par `::main`).
- Les symboles LLVM sont préfixés par l'espace (`agni_f.image.lire`, `%struct.image.Pixel`, etc.).
- Les types et constantes utilisent des noms simples dans le codegen (pas de préfixe namespace sur les agrégats LLVM).
- Collision de deux déclarations de même nom dans un même espace : erreur.
- Les appels de fonction qualifiés (`image::lire()`) ne sont pas supportés directement (le parser traite `ident::ident(...)` comme une variante denum) ; les appels utilisent des noms simples résolus par l'espace courant.

Tests : `cargo test` vert (214 unit + 10 CLI + 8 e2e + 5 lib_api), fmt/clippy propres.

---

## Mouvement B — le modèle mémoire

Les étapes 7 à 11 sont conçues ensemble. La cible est celle de Goose : les données **en ligne, à leur taille réelle**, sans pointeur caché ; une valeur croissante par pile de données, toujours au sommet, dont la croissance avance un pointeur ; des références qui survivent à la croissance ; des tranches qui regardent sans copier.

**Vue d'ensemble de la cible**

| Type | Stockage | Croissance |
| :--- | :--- | :--- |
| `T[k]` | `k` éléments en ligne, sans en-tête | aucune |
| `T[>..]` | en-tête `len` dans la variable, éléments au sommet d'une pile de données | avance du pointeur, en O(1) |
| `T[:]` | `(adresse, longueur)` | aucune : une vue |

- **Piles.** Chaque valeur `T[>..]` locale obtient sa propre pile de données (attribution simple, une par variable croissante). Tout le reste — chaînes, littéraux, valeurs promues — vit sur une pile commune, avec la discipline de portée actuelle. Le nombre de piles est connu à la compilation et passé au runtime.
- **Adresses stables.** Rien ne bouge jamais au-dessus d'une valeur croissante : une référence sur un élément reste valide.
- **`श्रेणी[T]`** devient un alias de `T[>..]` : le nom bilingue existant continue de fonctionner.

## Étape 7 — Éléments à leur taille réelle

**Objectif.** Fin des créneaux de 8 octets : un `श्रेणी[u8]` occupe un octet par élément, un `श्रेणी` de `रूपम्` embarque ses structures au lieu de pointer vers des copies.

**Conception.** Le codegen connaît le type des éléments, donc leur taille et leur alignement (`layout` dans `src/ty.rs`). Il adresse les éléments lui-même et n'utilise plus le runtime que pour allouer, vérifier les bornes et promouvoir.

**Étapes**

1. [x] `layout(Type) -> (taille, alignement)` dans `src/ty.rs` : scalaires, `रूपम्`, `जाति`, tableaux. Alignement naturel (N9).
2. [x] Runtime : `agni_array_new(len, taille_element)` ; suppression de `agni_array_get` et `agni_array_set`.
3. [x] Codegen : adressage typé des éléments ; `रूपम्` et `जाति` en ligne ; suppression de `emit_to_slot`, `emit_from_slot` et `copy_to_data_stack` pour les tableaux.
4. [x] Promotion au retour avec la taille d'élément.
5. [x] Tests, fixtures, documentation. `struct_array` et `array_push` aux benchmarks.

**Pièges**

- Un booléen `i1` s'écrit sur un octet en mémoire ; une `श्रेणी` de booléens passe de 8 à 1 octet par élément.
- Un `रूपम्` en ligne dans une `श्रेणी` n'a plus d'adresse stable si le tableau recopie. C'est vrai jusqu'à l'étape 8 : **ne pas annoncer d'adresses stables avant elle**.
- `emit_to_slot` sert aussi aux payloads d'enum et aux tâches capturées : chacun a sa règle.

**Critères d'acceptation.** `smriti_upayogah()` montre qu'une `श्रेणी` de 1000 `u8` occupe environ 1000 octets ; `struct_in_array` garde sa sortie ; les benchmarks ne régressent pas.

**Bilan étape 7.** Fait.
- `layout_size_and_align` / `layout_struct` / `layout_field_offset` dans `src/ty.rs` (résolveur `CustomResolver`), alignement naturel LLVM (N9).
- Runtime : `agni_array_new(len, elem_size)` et `agni_array_push(arr, elem_size)` (allocation d'un élément non initialisé, écriture typée par le codegen) ; `agni_array_promote(arr, elem_size, entry_top, marks0)` ; `agni_array_get`/`agni_array_set` supprimés. Bornes vérifiées par le codegen via `agni_array_len` + `agni_bounds_check` avant chaque GEP typé (l'en-tête `i64` de longueur précède les éléments : premier élément à +8 octets).
- Codegen : `ArrayLit`, `IndexAccess`, `IndexAssign`, `IndexAssignOp`, `generate_for`, push (y compris imbriqué) adressage typé (`bitcast` + `getelementptr inbounds` + `load`/`store` alignés sur le type) ; `श्रेणी[u8]` = 1 octet/élément, `सत्यम्` = 1 octet, structures embarquées en ligne. `IndexAccess` sur élément `Custom` retourne l'adresse de l'élément.
- `emit_to_slot`/`emit_from_slot`/`copy_to_data_stack` ne servent plus aux tableaux : ils subsistent alors uniquement pour les payloads de `जाति` (créneau `i64` dans l'enum, supprimé ensuite à l'étape II de [`PLAN_P1B.md`](PLAN_P1B.md)) et les captures de tâches `असमकालिक` (environnement à créneaux `i64`, supprimé à l'étape III de [`PLAN_P1B.md`](PLAN_P1B.md)).
- `agni_stack_alloc` : le pointeur retourné reste aligné sur 8 (padding avant), mais l'avancement est exact (`bytes` octets) — sinon l'extension en place des `योजय` d'éléments étroits tombait en recopie permanente.
- Pas d'adresses stables avant l'étape 8 : un `योजय` peut toujours recopier le tableau.
- Fixtures : `shreni_u8_real_size` (1000 `u8` par `योजय` = 1008 octets mesurés par `smriti_upayogah`), `shreni_satyam`, `struct_array_push` ; `struct_in_array` inchangée. Benchmarks : sorties conformes aux `.expected` ; `struct_array` −22 % et RSS ÷5 (structures en ligne), `array_push` +6,5 % (bande de bruit ±5 %, coût des appels `len`/`bounds_check` retiré du chemin chaud du push).

Tests : `cargo test` vert (215 unit + 10 CLI + 8 e2e + 5 lib_api), fmt/clippy propres (dont correction de la dérive clippy préexistante sur HEAD : `div_ceil`, complexité de type, etc.).

## Étape 8 — Piles multiples et famille de tableaux

**Objectif.** `T[k]`, `T[>..]`, et `योजय` en O(1) sans recopie, avec adresses stables.

**Conception**

- **Runtime.** Une pile de données devient une structure (base, capacité, sommet, marques de portée) et le runtime en gère N par thread. Les appels prennent l'identifiant de pile en constante.
- **`T[>..]`.** La variable porte `len` sur la pile native ; ses éléments sont au sommet de sa pile. `योजय` : allouer, écrire, incrémenter `len`. Pas de capacité, pas de recopie : un dépassement atteint la page de garde et avorte proprement.
- **Portée.** À la sortie de la portée de la variable, sa pile est ramenée à sa marque. Une réaffectation `a = []` revient à vider.
- **`T[k]`.** Un tableau LLVM `[k x T]` en ligne, dans la variable ou dans un champ. L'index est vérifié contre `k`.
- **Retour.** Rendre un `T[>..]` le recopie sur la pile de l'appelant, comme aujourd'hui pour une `श्रेणी`. La construction sur place de Goose (une fonction écrit directement dans la variable de l'appelant) vient plus tard.

**Étapes**

1. [x] Runtime : structure de pile, N piles, page de garde, API par identifiant.
2. [x] Codegen : attribution des piles (une par variable `T[>..]` locale), sauvegarde et restauration par portée.
3. [x] Type : `T[>..]`, syntaxe et `श्रेणी[T]` comme alias.
4. [x] `T[k]`.
5. [x] Analyse d'échappement sur le nouveau modèle.
6. [x] Tests, fixtures, documentation. `array_push_two` au benchmark.

**Pièges**

- L'analyse d'échappement actuelle raisonne sur **une** pile et sur une fraîcheur linéaire. Avec N piles, « frais » devient « au sommet de **sa** pile ».
- Une tâche `असमकालिक` capture des valeurs : elle doit obtenir ses propres piles.
- Le tableau vide `[]` sans annotation vaut aujourd'hui `पूर्णाङ्कः` : garder cette inference.

**Critères d'acceptation.** Deux tableaux croissent en alternance dans la même portée en O(1) chacun (`array_push_two` s'effondre) ; `mana t: i32[4] = …` s'indexe avec vérification ; l'ancien `tests/programs/fail/escape_*` est refusé pour les mêmes raisons.

**Bilan étape 8.** Fait.
- Runtime multi-piles : `AgniStack` (base, capacité, sommet, marques) en tableau par thread, création paresseuse par identifiant ; pile 0 = pile commune historique (API publique inchangée). Chaque pile `mmap` de 64 Mo est suivie d'une page de garde `PROT_NONE` : un dépassement par écriture directe avorte proprement (handler SIGSEGV, message puis exit 1). API par identifiant : `agni_stack_alloc_id/save_id/restore_id/top_id/base_id/set_top_id`, `agni_array_push_id`, `agni_array_reset_to_stack` ; la jointure des tâches reste réservée à la pile commune.
- Types : `T[>..]` est un alias exact de `श्रेणी[T]` ; nouveau `Type::FixedArray(T, k)` pour `T[k]` (suffixes postfixes répétables au parseur, layout `[k x T]`, littéral annoté de longueur exacte vérifiée au typage).
- Codegen `T[>..]` : chaque variable locale croissante reçoit un identifiant de pile propre (compteur par fonction) ; l'en-tête (longueur `i64`) et les éléments vivent sur sa pile, l'invariant « valeur = pointeur d'en-tête » est conservé partout. `योजय` sur une telle variable = `agni_array_push_id` (avancement exact, jamais de recopie, adresses stables) ; littéraux construits sur place ; déclaration/affectation entre locales = copie des éléments sur la pile cible (retour au sommet sauvegardé puis `memmove` via `agni_array_reset_to_stack`). Sommet sauvegardé à la déclaration, restauré aux sorties de portée, de boucle (`त्यज`/`पुनः` inclus) et de fonction (après jointure des tâches et promotion). Retour d'une `श्रेणी` toujours promu sur la pile commune au niveau d'entrée. Les paramètres `श्रेणी` partagent le tableau de l'appelant (pile commune, repli par recopie au push) ; champs et éléments imbriqués restent sur la pile commune.
- Codegen `T[k]` : `[k x T]` LLVM en ligne (variables, champs, paramètres par pointeur avec copie à l'entrée, retours matérialisés), GEP `0, idx` borné contre la constante `k` (`agni_bounds_check`), `len`/`dairghyam` = constante, push refusé au typage.
- Échappement : « frais » devient « au sommet de sa pile » via `VarInfo.growable` (variables locales `श्रेणी` uniquement). Push et affectation vers une croissante locale depuis un `क्षेत्र` plus profond sont admis (copie sur sa pile ; provenance effective = niveau de la variable + références internes masquées, vérifiées). Restent refusés : éléments frais poussés dans une croissante externe, toute écriture vers paramètre/champ/élément (pile commune), chaînes copiées dans des variables externes. La fixture `escape_via_alias` (devenue sûre par copie) est déplacée en `run/shreni_assign_in_scope` ; `escape_builtin_alloc` et `escape_field_assign` restent en échec — mêmes raisons (pointeurs vers la pile commune).
- Sémantique nouvelle à connaître : déclarer/affecter entre variables locales croissantes **copie** les éléments (plus d'aliasing entre locales) ; un paramètre partage le tableau de l'appelant jusqu'à un éventuel push (recopie).

Critères : `array_push_two` 85 ms → 4,1 ms (−95 %, benchmark) ; `mana t: i32[4]` indexé avec vérification (`fixed_array`, `panic/fixed_array_oob`) ; `escape_builtin_alloc`/`escape_field_assign` toujours refusés.

Tests : `cargo test` vert (219 unit + 10 CLI + 8 e2e + 5 lib_api), fmt/clippy propres.

## Étape 9 — Références

**Objectif.** `T&`, `const T&`, `&lvalue`, l'accès transparent, `r .= &x`, `r .== s`.

**Conception.** Sans annotation de durée de vie. Chaque référence a une **racine** : la variable qui possède le stockage visé. Une référence ne peut pas survivre à sa racine, ni être rangée dans une destination dont la portée est plus courte. L'analyse existante a déjà les niveaux de portée (`decl`) et la provenance (`Prov`) : c'est le point de départ, pas un remplacement.

**Étapes**

1. [x] Type `Ref { pointee, const }` ; syntaxe, `&`, accès transparent.
2. [x] Racines : racine d'une référence, transfert par affectation, argument et retour.
3. [x] Règle de survie : erreur « référence enracinée à `x`, rangée dans `y` qui ne lui survit pas », avec les deux positions.
4. [x] `.=`, `.==`, `.!=`.
5. [x] Référence au résultat de `योजय` ; référence à un élément d'un `T[>..]`, stable après croissance.
6. [x] Tests, fixtures, documentation.

**Critères d'acceptation.** L'exemple « mémoire ne bouge jamais » de Goose fonctionne : une référence au premier élément reste valide après un million de `योजय` ; une référence à une variable locale rendue par une fonction est refusée.

**Bilan étape 9.** Fait.
- Jetons `.=` / `.==` / `.!=` ; `Type::Ref { pointee, is_const }`, suffixe `T&`, préfixe `const T&` au parseur ; expression `&emplacement` (`ExprKind::RefOf`) ; instruction `r .= &x` (`RefAssign`).
- Racines et survie sur l'analyse existante (`decl`/`Prov`) : la provenance d'une référence est le niveau de stockage de sa racine (`place_storage`, lecture de `prov.top` pour une variable référence) ; `holds_ds(Ref)` = vrai (masquage conservateur). `r .= &x` vérifie `hi ≤ decl(r)` avec erreur à deux positions (« référence enracinée à `x` », « rangée dans `y` qui ne lui survit pas ») ; un retour de référence de racine locale (niveau ≥ 1) est refusé ; argument/retour/champ/élément passent par les `store_check` et résumés existants. `&` exige un emplacement (variable, `idam`, champ, élément) ; référence de référence refusée.
- Accès transparent : champ, indice, méthode, opérandes unaires/binaires et conditions déréférencent un niveau au typage (`deref_if_ref` au codegen : chargement sauf `रूपम्`/tableau fixe dont la valeur est déjà le pointeur). `r = v` écrit au travers (refusé si `const`), `r op= e` aussi ; `.==`/`.!=` comparent les pointeurs (`icmp` sur le type pointeur de référence).
- Codegen : `generate_place_ptr` (variable/champ/élément, conteneur déréférencé), `&` = adresse du stockage ; push au travers d'une référence (chargement de l'en-tête, réécriture dans le stockage désigné en position d'instruction) ; références d'éléments de `T[>..]` stables (pile propre).
- Limites assumées : pas de méthodes au travers d'une `const T&` (Agni n'a pas de méthodes `const` ; `len` reste admis) ; push au travers d'une référence vers une croissante externe toujours refusé par le `decl` de la variable référence (conservateur) ; pas de référence de référence.

Critères : `run/ref_element_stable` (référence à `a[0]` valide après 1 000 000 de `योजय`, `.==` vrai), `run/references` (scalaire, champ/méthode/const, `.=`/`.==`) ; `fail/ref_return_local` refusé (« enracinée à `x` »).

Tests : `cargo test` vert (222 unit + 10 CLI + 8 e2e + 5 lib_api), fmt/clippy propres.

## Étape 10 — Tranches

**Objectif.** `T[:]`, `arr[a..b]`, `arr[..b]`, `arr[a..]`, `arr[:]`.

**Conception.** `(adresse, longueur)`, par valeur. Une fonction qui prend `T[:]` ne possède rien : c'est la fin du passage de `श्रेणी` par pointeur avec fraîcheur. Les règles de racine de l'étape 9 s'appliquent à la tranche entière.

**Étapes**

1. [x] Type `Slice { elem }` et syntaxe.
2. [x] Construction depuis la famille de tableaux, vérification des bornes.
3. [x] `for x in tranche` par valeur (par référence : voir étape 9, `&s[i]`).
4. [x] Réaffecter le passage des tableaux aux fonctions.
5. [x] Tests, documentation.

**Bilan étape 10.** Fait.
- `Type::Slice(elem)` (`T[:]`, suffixe au parseur) ; `Range.start/end` passent en `Option` (bornes omises) — formes `arr[a..b]`, `arr[..b]`, `arr[a..]`, `arr[:]`, plus `..=` inclusif. Le parseur d'indice traite `[:]` et `[..`/`[..=` en tête ; les autres contextes d'intervalle (boucle `प्रति`, motifs) exigent les deux bornes.
- Vue `(adresse, longueur)` par valeur : agrégat LLVM `{T*, i64}` circulant par pointeur vers son alloca (même invariant que `Custom`/fixe : paramètres par pointeur copiés à l'entrée, retours matérialisés). Création bornée sur les trois familles (en-tête+données `श्रेणी` via le GEP à +8, `[k x T]` en ligne, tranche de tranche) : `agni_bounds_check` sur les deux bornes contre `len+1` et panic dédiée si `début > fin`. Indexation, écriture, boucle `प्रति`, `&s[i]`, push imbriqué dans un élément de tranche passent par les champs de la vue.
- Racines (étape 9) appliquées à la tranche entière : provenance = niveau de stockage du conteneur (`prov.top`) ; en découlent le refus du retour d'une tranche de variable locale, le refus du rangement dans un emplacement plus court que le conteneur, et l'acceptation des tranches de paramètres (racine externe, niveau 0). Le passage de tableaux aux fonctions par `T[:]` ne possède rien : l'appelé voit les données de l'appelant sans copie.
- Limites : pas de `योजय` sur tranche (vue non propriétaire, refusé au typage) ; pas d'assignation à une tranche (`a[1..2] = …` refusé au typage ; écrire par élément) ; pas d'égalité de tranches (`==` refusé — comparer les éléments).

Critères : `run/slices` (les trois familles, écriture au travers, paramètre `T[:]`, boucle, inclusif, tranche rendue depuis un paramètre) ; panics `slice_oob` et `slice_inverted`.

Tests : `cargo test` vert (225 unit + 10 CLI + 8 e2e + 5 lib_api), fmt/clippy propres.

## Étape 11 — Chaînes sur `u8`

**Objectif.** Une chaîne est un tableau d'octets : `u8[>..]` en construction, `u8[]` figée, `const u8[:]` en lecture.

**Étapes**

1. [x] Littéraux de chaîne en `const u8[:]` statiques.
2. [x] `+` construit un `u8[>..]` ; `==` compare des tranches.
3. [x] `वाक्यम्` / `vakyam` devient un alias de `u8[>..]`.
4. [x] `%s` de `मुद्रय` accepte la famille ; runtime de chaînes sur `(adresse, longueur)`.
5. [x] Migration de `std/vakya.ag`.
6. [x] Tests, documentation.

**Bilan étape 11.** Fait.
- `Type::Vakya` supprimé : `वाक्यम्`/`vakyam`/`string`/`str` parsés en `श्रेणी[u8]` ; les littéraux ont le type `const u8[:]` (`Slice[u8]`, vue statique zéro-copie sur le global NUL-terminé existant). La famille `u8` (`u8[>..]`, `u8[k]`, `const u8[:]`) est acceptée partout où une chaîne est attendue, avec conversions aux sites d'affectation (`shreni ← slice/fixe` par copie `agni_array_from_bytes`, `slice ← shreni/fixe` par vue complète) — y compris les éléments de littéraux tableaux (`["a","b"]` = `श्रेणी[श्रेणी[u8]]`, éléments convertis), les payloads d'enum et le push de littéraux.
- `+` sur deux valeurs de la famille construit un nouveau `u8[>..]` (`agni_bytes_concat` sur `(adresse, longueur)` des deux côtés) ; `==`/`!=` comparent les octets (`agni_bytes_cmp` lexicographique, longueur comprise). Le runtime de chaînes historique en C (`agni_string_concat`, `agni_vakya_*` comparaison/longueur/promotion) est supprimé ; les API C restantes (parsing strict, fichiers, `printf %s`) passent par `agni_bytes_to_cstr` (copie NUL-terminée) et les résultats C reviennent par `agni_cstr_to_shreni` (`vakya_sankhya`, lecture de fichier/ligne). `args()` rend des chaînes en-tête (`श्रेणी[श्रेणी[u8]]`, éléments enveloppés par le runtime au démarrage).
- Builtins : `ParamSpec::Utf8Family` pour `anka_patha`, `dashamsha_patha`, `sanchika_*`, `vakya_dairghyam/antarbhavati/tulana` ; `%s` de `mudraya` accepte la famille (copie C à l'impression, formats littéraux inclus). `std/vakya.ag` fonctionne **sans modification** (l'alias suffit).
- Conséquences assumées : `mana s = "…"` infère une tranche (vue statique, pas de push — déclarer `vakyam` pour une chaîne croissante copiée sur pile propre) ; les chaînes issues de `+`/conversions vivent sur la pile commune jusqu'à copie dans une variable croissante ; la promotion au retour passe par `agni_array_promote` comme toute `श्रेणी`.

Tests : `cargo test` vert (225 unit + 10 CLI + 8 e2e + 5 lib_api, exemples et std inclus), fmt/clippy propres.

**Pièges.** C'est la dernière grande rupture de P1 : plus aucun code ne devrait être écrit sur le `वाक्यम्` actuel en attendant.

---

## Mouvement C — généricité

**Revue P1 (correctifs après les étapes 7–11).**
- Bloquant corrigé : une référence ou une tranche vers un stockage local (alloca ou pile propre d'une variable croissante) pouvait être rangée dans un objet de l'appelant (`idam.r = &x`, `a[0] = &x`, tranche dans un champ) — la valeur survivait au retour et pointait vers une frame morte (prouvé : elle prenait la valeur d'un appel ultérieur). La provenance porte désormais un marqueur `dies` (« atteint un stockage qui ne survit pas au retour »), propagé par `join`/`inner`/`absorb`, produit par `&lieu` et les tranches de conteneurs locaux ainsi que par les variables croissantes locales ; `store_check` refuse tout rangement niveau 0 (`dies`), les appels « fuyants » rejettent les arguments mourants vers des objets de l'appelant, et un retour n'emporte une valeur `dies` que si le codegen la recopie (une `श्रेणी` rendue seule, sans vue dans ses éléments).
- Régression de l'étape 11 corrigée : les jonctions `परीक्ष`/`यदि` mettaient les références dans le sac des types à valeur-pointeur (leur valeur est le pointeur lui-même, pas un slot) — une référence rendue par branche valait son adresse.
- Provenance du `परीक्ष` : fusion des provenances de TOUS les bras (comme `यदि`), au lieu du premier seul — une branche `&locale` ne fuyait plus.
- Accès transparent complété : `b.r = v` et `b.r op= e` (champ référence), `a[i] = v` / `a[i] op= e` (élément référence) écrivent au travers ; `&b.r` (auto-déréférencement), `dairghyam(r)`, `प्रति … अनु r`, `mudraya("%ld", r)` acceptés. `&x` sur une variable `मान` scalaire donne une `const T&` (anti-contournement de l'immuabilité) ; écrire au travers d'une référence `मान` est permis (mutation du référé, pas de la référence — `r .= …` reste soumis à `parivartya`).
- Message N6 (retour multiple) mis à jour (l'étape 8 est livrée ; le refus demeure, sans promotion généralisée). Limites documentées dans la référence : vues figées (une tranche/référence d'élément ne suit ni recopie ni réaffectation du conteneur), course parent/tâche sur une valeur capturée.
- Revues parallèles runtime/codegen/front-end interrompues par le quota du fournisseur (2026-12-10) : couvertes par relecture ciblée et tests adverses manuels (fuites ci-dessus, `gcc -Wall -Wextra -Wpedantic` propre, parseur robuste aux entrées tronquées) ; à relancer si souhaité.

## Étape 12 — Généricité

**Objectif.** `<T>`, paramètres non typés, monomorphisation, `जाति<T>`.

**Conception.** Les types arguments se déduisent des arguments aux appels ; sinon on les écrit. Chaque spécialisation est une fonction à part, avec un symbole suffixé. Une passe de monomorphisation s'intercale entre le typage et le codegen. `Option<T>` et `Result<T, E>` sont des `जाति` génériques de la stdlib. Les fonctions valeurs et `const if` viennent ensuite (P2).

**Étapes**

1. [x] Syntaxe des paramètres de type ; Vérificateur.
2. [x] Passe de monomorphisation ; détection des spécialisations infinies.
3. [x] `रूपम्<T>`, `जाति<T>`.
4. [x] `std` : `Option`, `Result`.
5. [x] Tests, documentation.

## Étape 13 — Clôture

1. [x] Promotion à la sortie d'un `क्षेत्र` d'un `रूपम्` ou d'un `जाति` qui contient un champ alloué sur la Data Stack.
2. [x] Variables non initialisées : la règle est déjà garantie par l'initialisation obligatoire. Ajouter le test qui l'épingle.
3. [x] Relancer benchmarks et fuzzing ; mettre à jour `TODO.md`, `README.md`, cette page.

---

## État d'avancement

Ce qui est fait, ce qui ne l'est pas, et ce qui a été appris.

**Étapes 12 et 13.** Faites (clôture P1). Généricité par monomorphisation complète (`<T>`, paramètres non typés polymorphes N10 sauf dans les signatures de `धर्म`, `रूपम्<T>`, `जाति<T>`, `साधयति`, détection de spécialisations infinies) et `Option<T>` / `Result<T, E>` dans `std/vikalpa.ag` (importés par `std/mula.ag`). Étape 13 : promotion récursive en deux phases au retour (`प्रतिगच्छ`) pour toute fonction ou méthode retournant une `श्रेणी`, `रूपम्`, `जाति` ou tableau fixe avec allocations Data Stack (hors vues locales) ; test épinglant l'initialisation obligatoire des variables ; `fuzz` vérifié (`cargo check`), benchmarks relancés (`benches/results/8b0460d.md`). La fin de P1 — payloads de `जाति` en ligne (tâche 4), invariant « `योजय` sans recopie » (tâche 5), suppression des créneaux `i64` et captures typées — a été menée à bien dans [`PLAN_P1B.md`](PLAN_P1B.md).

**Étape 1.** Fait. Vérifiée de bout en bout : `0xFF_AA` vaut 65450, `'A'` vaut 65, `"\\x41\\x62"` vaut `Ab`, `!satyam` vaut `मिथ्या`, `agnic run prog.ag -- un deux` transmet ses arguments à `args()`, `agnic toolchain` rend compte de `llc`, `gcc` et de la stdlib (code 1 s'il en manque un). Un `_` mal placé (`1__0`, `1_`) est une erreur du lexer, comme dans Goose ; `_1` reste un identifiant. Le nom sanskrit retenu pour `args()` est `तर्काः` / `tarkah`.

**Étape 2.** Fait. `StatementKind::If`/`Match` ont disparu au profit de `ExprKind::{Block, If, Match}` ; un bloc rend sa dernière expression sans terminateur, `अन्यथा यदि` s'enchaîne, un bras de `परीक्ष` peut être une expression seule. Le typeur suit la divergence (`प्रतिगच्छ`, `त्यज`, `पुनः`) : un bras divergent ne fixe pas le type, les autres doivent s'accorder, un `यदि` sans `अन्यथा` n'a pas de valeur ; la portée du bloc est isolée sans rollback de la Data Stack. Codegen : alloca hoisté pour le résultat, écriture par bras non divergent, chargement à la jonction, bloc mort rouvert après un terminateur. 6 tests unitaires, 3 fixtures `run`, 5 fixtures `fail`, exemple bilingue `prayogah`. Limite connue : un littéral seul ne prend pas le type contextuel attendu à l'extérieur d'un `यदि`/`परीक्ष` (ex. `mana x: u8 = yadi ... { 1 } ...`).

**Étape 3.** Fait. `प्रति i अनु …` parcourt un intervalle exclusif/inclusif, un entier nu ou une `श्रेणी` ; les bornes sont évaluées une fois, la variable de boucle est immuable et limitée au corps, et un intervalle sur `u8` donne une variable `u8`. `त्यज` / `पुनः` fonctionnent, y compris dans des boucles imbriquées ; le parcours d'une `श्रेणी` recopie chaque élément. Un intervalle reste sans type propre : hors en-tête de boucle et hors motif, le typeur le refuse. `परीक्ष` accepte les motifs `1`, `-1`, `a..b`, `a..=b`, `A | B` et `_` sur les entiers (joker obligatoire pour l'exhaustivité, constantes bornées au type filtré) ; sur une `जाति`, les variantes peuvent partager un bras, sans liaison de payload dans une alternative. Codegen : compteur et borne en alloca, `switch` pour les enums, chaîne de comparaisons pour les entiers, boucle avec test de dernière valeur pour `..=` (pas de débordement à `u8::MAX`). 8 tests unitaires, 3 fixtures `run`, 4 fixtures `fail`, exemple bilingue `chakra`, docs et grammaire VS Code à jour.

**Étape 4.** Fait. Retours multiples `-> T1, T2, …` et déconstruction `mana a, b = f();` (joker `_` accepté). AST : `Type::Tuple(Vec<Type>)` interne, `ExprKind::TupleLit`, `StatementKind::TupleDecl`. Parser : `parse_return_type` pour la liste ; `parse_var_decl` refuse l'annotation et accepte `Ident`/`क्षेत्रम्`/`_` ; `parse_return` construit un `TupleLit`. Typechecker : `validate_type` n'accepte `Tuple` qu'en `TypePos::Return` avec éléments scalaires/`रूपम्`/`जाति` (refus `श्रेणी`/`वाक्यम्`/`शून्यम्`/`नाडी`/`प्रतिज्ञा`/imbriqué, message vers étape 8 N6) ; `check_return` vérifie élément par élément, `fresh` si provenance `hi ≥ 1` ; `TupleDecl` vérifie arité, noms uniques, lie chaque variable avec provenance masquée ; rejets explicites : `VarDecl` simple, expression seule, opérandes binaires, éléments de `श्रेणी`. Codegen : signature LLVM `{ T1, T2 }`, `insertvalue` pour construire le retour, `extractvalue` pour déconstruire, `Custom` chargé avant `insertvalue` / stocké après `extractvalue` ; `emit_call` branche générique (registre). 10 tests unitaires (parser 1, typechecker 1, codegen 2, types/program 6), 3 fixtures `run`, 2 fixtures `fail`, exemple bilingue `vibhajanam`/`vibhajanam_latin`, docs `reference.html` §10 + annexe C, `README.md` dictionnaire.

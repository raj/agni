# 🔥 Feuille de route vers la production : Agni (अग्नि)

Ce document répertorie l'ensemble des chantiers nécessaires pour faire évoluer **Agni** d'un prototype fonctionnel vers un langage de programmation **robuste, sûr, performant et prêt pour la production**.

---

## 📌 Sommaire
1. [Phase 1 : Frontend & Diagnostics (Erreurs & Lexing)](#phase-1--frontend--diagnostics)
2. [Phase 2 : Système de Types Statique Explicite & Paradigme Hybride](#phase-2--système-de-types-statique-explicite--paradigme-hybride)
3. [Phase 3 : Modèle de Mémoire & Runtime](#phase-3--modèle-de-mémoire--runtime)
4. [Phase 4 : Concurrence Structurée & Contextes (Style Kotlin Coroutines)](#phase-4--concurrence-structurée--contextes)
5. [Phase 5 : Backend LLVM & Optimisations Industrielles](#phase-5--backend-llvm--optimisations-industrielles)
6. [Phase 6 : Bibliothèque Standard (*Mūla* / मूल)](#phase-6--bibliothèque-standard-mūla--मूल)
7. [Phase 7 : Outillage Développeur (LSP, Formatter, Gestionnaire de paquets)](#phase-7--outillage-développeur)
8. [Phase 8 : Qualité, Fuzzing & CI/CD](#phase-8--qualité-fuzzing--cicd)

---

## Phase 1 : Frontend & Diagnostics

L'expérience développeur commence par des messages d'erreur précis et compréhensibles.

- [x] **Lexer de base** : Support UTF-8 bilingue (Devanāgarī + Latin), chiffres sanskrits (`०..९`), dandas (`॥`).
- [ ] **Diagnostics enrichis (Style Rust / Clang)** :
  - [ ] Intégrer une bibliothèque de diagnostics visuels (ex: `miette` ou `codespan-reporting`).
  - [ ] Afficher des extraits du code source avec pointeurs colorés (`^^^`), numéro de ligne, colonne et suggestions de correction (« *Vouliez-vous dire प्रतिगच्छ ?* »).
- [ ] **Gestion avancée de l'Unicode** :
  - [ ] Normalisation Unicode NFC / NFD (pour éviter qu'une lettre avec accent ou matra combiné ne soit vue comme un token différent selon l'éditeur).
  - [ ] Support complet des ligatures et des consonnes conjointes sanskrites dans les identifiants.
- [ ] **Grammaire & Parsing avancés** :
  - [ ] Support complet des fonctions multi-arguments typées (`कार्यम् योग(क: पूर्णाङ्कः, ख: पूर्णाङ्कः) -> पूर्णाङ्कः`).
  - [ ] Structures / Enregistrements (`संरचना` / `sanrachana` ou `रूपम्` / `rupam`).
  - [ ] Tableaux statiques et dynamiques (`श्रेणी` / `shreni`).
  - [ ] Système de modules et d'imports (`आयात` / `aayaata` = `import`).

---

## Phase 2 : Système de Types Statique Explicite & Paradigme Hybride

Agni adopte un **typage statique explicite et rigoureux** : toutes les signatures, structures et interfaces sont typées de façon déclarative et vérifiées avant l'émission de code LLVM, avec inférence locale optionnelle pour le confort de frappe.

- [ ] **Typage Statique Explicite (Syntaxe & Notation avec `:`)** :
  - [ ] **Variables typées explicitement** : support de la notation `মান नाम: प्रकार = मूल्यम् ;` (ex: `मान वयः: पूर्णाङ्कः = २५ ;` / `mana vayah: purnanka = 25;`).
  - [ ] **Contrats de fonctions obligatoirement typés** : tous les paramètres et valeurs de retour de fonctions doivent spécifier leur type (`कार्यम् योग(क: पूर्णाङ्कः, ख: पूर्णाङ्कः) -> पूर्णाङ्कः`).
  - [ ] **Champs de structures strictement typés** : les membres de `रूपम्` doivent déclarer leur type sans ambiguïté.
  - [ ] **Inférence locale de confort** : pour les variables locales simples, le type peut être omis si la valeur d'initialisation est sans équivoque (`मान x = १०;` infère `पूर्णाङ्कः`).

- [ ] **Vérificateur de Types Statique (*TypeChecker Pass* & Typed AST)** :
  - [ ] Construction d'un AST typé (*Typed AST*) entre l'étape de parsing et le codegen LLVM.
  - [ ] Vérification stricte des types dans les opérations arithmétiques, comparaisons et retours de fonctions (rejet immédiat de toute incohérence à la compilation).
  - [ ] Émission de messages d'erreurs de typage explicites et pédagogiques (ex: *« Incohérence de type à la ligne X : attendu 'पूर्णाङ्कः', trouvé 'वाक्यम्' »*).
  - [ ] Exportation des informations de types vers `agni-lsp` pour l'affichage au survol (*hover*), l'autocomplétion contextuelle et le refactoring sécurisé.

- [ ] **Types primitifs complets** :
  - [x] `पूर्णाङ्कः` / `purnanka` (Entier 64-bit).
  - [ ] Entiers dimensionnés : `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`.
  - [ ] Nombres flottants : `दशांशः` / `dashamsha` (`f32`, `f64`).
  - [ ] Booléens stricts : `सत्यम्` (`true`) / `मिथ्या` (`false`).
  - [ ] Caractères et chaînes sécurisées : `अक्षरम्` / `aksharam` (`char` Unicode 32-bit), `वाक्यम्` / `vakyam` (`String` UTF-8).

- [ ] **Modélisation Orientée Objet (Structures & Traits/Dharma)** :
  - [ ] **Structures de données (`रूपम्` / `Rūpam`)** : définition de types avec champs nommés et constructeurs.
  - [ ] **Traits / Interfaces (`धर्मः` / `Dharmaḥ`)** : spécification de contrats de méthodes définissant le comportement d'un objet.
  - [ ] **Implémentation de méthodes (`साधयति` / `Sādhayati`)** : attachement de méthodes aux structures (`Type sadhayati Dharma { ... }`).
  - [ ] **Référence à l'instance courante (`इदम्` / `Idam` = `self`/`this`)** : accès direct aux champs via `इदम्.champ`.
  - [ ] **Visibilité & Encapsulation** : `गुप्‍त` / `gupta` (privé) et `प्रकट` / `prakata` (public).

- [ ] **Paradigme Fonctionnel (Immutabilité, Lambdas & HOF)** :
  - [ ] **Fonctions de premier ordre & Fermetures (`विधिः` / `Vidhiḥ` ou `(x) => expr`)** : les fonctions peuvent être passées en paramètres et stockées dans des variables.
  - [ ] **Immutabilité par défaut** : les variables déclarées avec `मान` sont immuables ; mot-clé explicite pour la mutabilité (`परिवर्त्य` / `parivartya`).
  - [ ] **Fonctions d'ordre supérieur natives sur collections** :
    - [ ] `परिवर्तय` / `parivartaya` : transformation élément par élément (`map`).
    - [ ] `छानय` / `chanaya` : filtrage par prédicat (`filter`).
    - [ ] `सङ्क्षिप` / `sankshipa` : accumulation / réduction (`reduce` / `fold`).
  - [ ] **Filtrage par motif exhaustif (`परीक्ष` / `Parīkṣa` = `match`)** : déconstruction déclarative de données et structures.

- [ ] **Types algébriques & Élimination des Nulls** :
  - [ ] Enums avec données associées (`जाति` / `Jāti`).
  - [ ] Type Option sécurisé : `अस्ति(valeur)` / `Asti` vs `शून्यम्` / `Shunyam` (éradication totale des `NullPointerException`).
  - [ ] Type Résultat : `सफलम्(valeur)` / `Safalam` vs `दोषः(erreur)` / `Doshah` pour la gestion des erreurs typées.

- [ ] **Inférence de types & Contrôle sémantique** :
  - [ ] Inférence locale automatique du type des variables et lambdas.
  - [ ] Détection des variables non initialisées et du code mort.
  - [ ] Vérification de l'exhaustivité des motifs dans les blocs `परीक्ष`.

---

## Phase 3 : Modèle de Mémoire & Runtime (Style Goose : Data Stacks & Bump Pointer)

Agni adopte le modèle architectural de **Goose** : allocation ultra-rapide par pointeur glissant (*pointer bump*) sur des piles de données gérées par le compilateur, avec libération instantanée par scope, sans Garbage Collector et sans la complexité des durées de vie manuelles de Rust.

- [ ] **Architecture des Piles de Données (*Data Stacks*)** :
  - [ ] Réservation d'une zone contiguë de mémoire par thread / coroutine (*Data Stack*).
  - [ ] **Allocation par incrément de pointeur (*Pointer Bump*)** : allouer un tableau, une chaîne ou une structure consiste en une simple addition sur le pointeur de pile (quelques cycles CPU, zéro appel système `malloc`).
  - [ ] **Libération instantanée par Scope (`क्षेत्रम्` / `Kshetram`)** : à la sortie d'un bloc de portée, le pointeur de pile revient à sa valeur initiale, libérant instantanément tous les objets alloués en une seule instruction processeur (pas de destructeurs récursifs lents).
- [ ] **Sécurité mémoire inférée sans annotations (Zéro Borrow Checker complexe)** :
  - [ ] Analyse d'échappement statique (*Escape Analysis*) : le compilateur infère automatiquement l'objet racine de chaque référence.
  - [ ] Promotion ou copie automatique vers la pile appelante lors d'un retour (`प्रतिगच्छ`) d'une structure ou chaîne, garantissant l'absence totale de pointeurs pendants (*dangling pointers*).
  - [ ] Aucune annotation manuelle de durée de vie requise pour le développeur (aucun `'a`, aucun `Pin`, aucun `Arc<Mutex<...>>`).
- [ ] **Structures de données plates et contiguës (*Inline / Flat Layout*)** :
  - [ ] Organisation contiguë en mémoire des chaînes et tableaux imbriqués (évite les pointeurs dispersés, optimise le cache L1/L2 du processeur).
  - [ ] Chaînes dynamiques UTF-8 et tableaux redimensionnables stables sur la pile de données.
- [ ] **Gestion des erreurs d'exécution (Panics & Crashes)** :
  - [ ] Détection du débordement arithmétique (*integer overflow*) en mode Debug.
  - [ ] Vérification automatique des bornes de tableaux (*bounds checking*).
  - [ ] Émission de Stack Traces lisibles avec symboles dé-manglés en cas de panic.

---

## Phase 4 : Concurrence Structurée & Contextes

Modèle moderne de fibres et coroutines inspiré de Kotlin, permettant l'asynchronisme sans blocage et la composition de contextes.

- [ ] **Modèle de Concurrence Structurée (`क्षेत्रम्` / `Kshetram` = Scope)** :
  - [ ] Hiérarchie parent-enfant : un bloc `क्षेत्र` attend automatiquement que toutes ses sous-tâches soient terminées avant de sortir.
  - [ ] Propagation automatique de l'annulation : si une coroutine échoue ou est annulée, tous ses enfants sont annulés en cascade.
- [ ] **Contextes composables (`सन्दर्भः` / `Sandarbha` ou `प्रसङ्गः` / `Prasanga`)** :
  - [ ] Composition de contextes via l'opérateur `+` : `नियोजक::गणना + नाम("tâche-1") + त्रुटिरक्षक(...)`.
  - [ ] Éléments de contexte :
    - [ ] **Ordonnanceurs (`नियोजकः` / `Niyojaka`)** : `नियोजक::गणना` (CPU / Default), `नियोजक::आदानप्रदान` (I/O bloquantes), `नियोजक::अप्रतिबद्ध` (Unconfined).
    - [ ] **Nom de coroutine (`नाम` / `Nama`)** pour le débogage et traçage.
    - [ ] **Gestionnaire d'exceptions (`त्रुटिरक्षक` / `Trutirakshaka`)**.
- [ ] **Coroutines légères & Intégration LLVM Coroutines** :
  - [ ] Utilisation des intrinsèques LLVM `@llvm.coro.*` pour transformer les fonctions suspendables (`विराम` / `virama`) en machines à états ultra-légères sans surcoût de thread OS.
  - [ ] Primitives asynchrones :
    - [ ] `असमकालिक { ... }` / `asamakalika` : lance une coroutine et retourne un handle (`कार्यम्` / `Job`).
    - [ ] `प्रतीक्षस्व(job)` / `pratikshasva` : suspend la coroutine courante jusqu'à obtention du résultat (équivalent de `await`).
    - [ ] `समर्पण()` / `samarpana` : cède volontairement le CPU à d'autres coroutines (`yield`).
- [ ] **Communication par canaux (`नाडी` / `Nadi` = Channels CSP)** :
  - [ ] Canaux typés à passage de messages sans mémoire partagée (`प्रेषय` = send, `स्वीकुरु` = receive).
  - [ ] Canaux avec ou sans buffer (*rendez-vous channels*).

---

## Phase 5 : Backend LLVM & Optimisations Industrielles

Exploiter toute la puissance du moteur LLVM pour générer du code machine de classe mondiale.

- [x] **Pipeline LLVM de base** : Génération `.ll` -> Assemblage `llc` -> Liaison `gcc`.
- [ ] **Intégration native de l'API LLVM** :
  - [ ] Utiliser directement la bibliothèque LLVM (via `inkwell` ou bindings C directs) pour générer le code en mémoire sans dépendre d'un appel shell externe à `llc`.
- [ ] **Niveaux d'optimisation (Flags CLI)** :
  - [ ] `-O0` : Compilation instantanée pour le développement.
  - [ ] `-O2` / `-O3` : Optimisations agressives (vectorisation SIMD, déroulement de boucles, inlining).
  - [ ] `-Os` / `-Oz` : Optimisation de la taille du binaire (idéal pour l'embarqué).
- [ ] **Support des métadonnées de débogage (DWARF)** :
  - [ ] Générer les informations DWARF dans le code LLVM pour permettre le débogage pas à pas dans `gdb`, `lldb` ou VS Code.
- [ ] **Cross-compilation** :
  - [ ] Support des cibles x86_64 et AArch64 (ARM64 / Apple Silicon / Raspberry Pi).
  - [ ] Support de la cible WebAssembly (`wasm32-unknown-unknown`) pour exécuter du code Agni dans le navigateur.

---

## Phase 6 : Bibliothèque Standard (*Mūla* / मूल)

Une bibliothèque standard minimale et robuste écrite en Agni et en Rust/C.

- [ ] **Module E/S (`mula::io`)** :
  - [ ] Lecture et écriture de fichiers (`सञ्चिका` / `sanchika`).
  - [ ] Lecture depuis le terminal (`input` / `स्वीकुरु`).
- [ ] **Module Collections (`mula::sangraha`)** :
  - [ ] Vecteur dynamique (`सूची` / `suchee` = `Vec<T>`).
  - [ ] Table de hachage (`मानचित्र` / `manachitra` = `HashMap<K, V>`).
- [ ] **Module Système (`mula::vyavastha`)** :
  - [ ] Arguments de la ligne de commande.
  - [ ] Variables d'environnement.
  - [ ] Horloge et mesure du temps (`कालः` / `kalah`).
- [ ] **Module Mathématiques (`mula::ganita`)** :
  - [ ] Fonctions trigonométriques, racines carrées, puissances, nombres aléatoires.

---

## Phase 7 : Outillage Développeur (DX)

Un langage moderne ne peut réussir sans un écosystème d'outils de premier ordre.

- [ ] **LSP natif écrit 100% en Agni (`lsp/` - `agni-lsp`) [Projet Dogfooding]** :
  - [x] Initialisation du sous-projet `lsp/` avec point d'entrée `mukhyam.ag`.
  - [ ] Implémentation du protocole JSON-RPC 2.0 sur `stdin` / `stdout` en Agni.
  - [ ] **Autocomplétion bilingue** : suggestion des mots-clés sanskrits (`कार्यम्`, `मान`, `यदि`) et latins (`karyam`, `mana`).
  - [ ] **Documentation au survol (*Hover*)** : affichage des traductions, explications grammaticales et exemples de code.
  - [ ] **Diagnostics en temps réel** : publication des erreurs de syntaxe dès la frappe (`textDocument/publishDiagnostics`).
  - [ ] **Navigation dans le code** : saut à la définition (`Go to definition`) et recherche de symboles.
  - [ ] Extension VS Code minimale (`editors/vscode-agni`) reliant l'éditeur au binaire `agni-lsp`.
- [ ] **Grammaire Tree-sitter (`tree-sitter-agni`)** :
  - [ ] Coloration syntaxique officielle pour tous les éditeurs modernes.
- [ ] **Formateur de code (`agnic fmt`)** :
  - [ ] Formatage automatique et canonique du code Agni (indentation, alignement des dandas).
- [ ] **Linter (`agnic check`)** :
  - [ ] Détection des conventions non respectées et avertissements de performance.
- [ ] **Gestionnaire de paquets (`agni pkg`)** :
  - [ ] Fichier de configuration du projet (`Agni.toml`).
  - [ ] Résolution et téléchargement de dépendances externes.
- [ ] **Mode interactif (REPL - `agnic repl`)** :
  - [ ] Évaluer des expressions et fonctions Agni à la volée dans le terminal.

---

## Phase 8 : Qualité, Fuzzing & CI/CD

- [ ] **Suite de tests automatisés** :
  - [ ] Tests de non-régression sur le compilateur (lexing, parsing, codegen).
  - [ ] Tests différentiels de sortie d'exécution (snapshot testing avec `insta`).
- [ ] **Fuzzing continu** :
  - [ ] Fuzz testing avec `cargo-fuzz` sur le parser et le lexer pour s'assurer qu'aucun input Unicode invalide ne fait planter le compilateur (*panic / segfault*).
- [ ] **Pipeline CI/CD (GitHub Actions)** :
  - [ ] Build & Test automatiques sous Linux (Ubuntu), macOS et Windows à chaque commit.
  - [ ] Publication automatique des releases avec binaires précompilés.
- [ ] **Documentation officielle (« The Agni Book »)** :
  - [ ] Tutoriel pas à pas pour les débutants.
  - [ ] Spécification formelle de la grammaire et de la sémantique d'Agni.

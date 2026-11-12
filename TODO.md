# 🔥 Feuille de route vers la production : Agni (अग्नि)

Ce document répertorie l'ensemble des chantiers nécessaires pour faire évoluer **Agni** d'un prototype fonctionnel vers un langage de programmation **robuste, sûr, performant et prêt pour la production**.

---

## 📌 Sommaire
1. [Phase 1 : Frontend & Diagnostics (Erreurs & Lexing)](#phase-1--frontend--diagnostics)
2. [Phase 2 : Système de Types & Analyse Sémantique](#phase-2--système-de-types--analyse-sémantique)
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

## Phase 2 : Système de Types & Analyse Sémantique

Passer d'une simple validation syntaxique à un vérificateur de types statique formel (*TypeChecker*).

- [ ] **Types primitifs complets** :
  - [x] `पूर्णाङ्कः` / `purnanka` (Entier 64-bit).
  - [ ] Entiers dimensionnés : `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`.
  - [ ] Nombres flottants : `दशांशः` / `dashamsha` (`f32`, `f64`).
  - [ ] Booléens stricts : `सत्यम्` (`true`) / `मिथ्या` (`false`).
  - [ ] Caractères et chaînes sécurisées : `अक्षरम्` / `aksharam` (`char` Unicode 32-bit), `वाक्यम्` / `vakyam` (`String` UTF-8).
- [ ] **Types composites & Algébriques** :
  - [ ] Structures (`struct` avec champs nommés).
  - [ ] Enums & Types sommes avec correspondance de motifs (`match` / `परीक्ष` / `pariksha`).
  - [ ] Type Option / Résultat pour éliminer les pointeurs nuls (`अस्ति` / `asti` vs `शून्यम्` / `shunyam`).
- [ ] **Inférence de types locale** :
  - [ ] Déduire automatiquement le type des variables lors de `मान x = 42;`.
- [ ] **Contrôle sémantique** :
  - [ ] Détection des variables non initialisées.
  - [ ] Détection du code mort et des retours manquants dans toutes les branches.
  - [ ] Vérification de la portée des variables (*lexical scoping* & shadowing).

---

## Phase 3 : Modèle de Mémoire & Runtime

Définir comment Agni alloue et libère la mémoire en production.

- [ ] **Choix et implémentation de la gestion mémoire** :
  - *Option A (Système / Bas niveau)* : Modèle de possession et durée de vie (*Ownership / RAII* à la Rust/C++).
  - *Option B (Compilée moderne)* : Comptage de références automatique (*ARC* avec libération déterministe à la Swift/Mojo).
  - *Option C (Arenas & Allocateurs personnalisés)* : Idéal pour les moteurs de jeux et systèmes embarqués (à la Zig).
- [ ] **Gestion des chaînes dynamiques** :
  - [ ] Structure `AgniString` sur le tas (*heap*) avec taille, capacité et pointeur d'octets UTF-8.
  - [ ] Opérations : concaténation, découpage (*slice*), longueur en caractères Unicode.
- [ ] **Gestion des erreurs d'exécution (Panics & Crashes)** :
  - [ ] Détection du débordement arithmétique (*integer overflow*) en mode Debug.
  - [ ] Vérification des bornes de tableaux (*bounds checking*).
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

- [ ] **LSP (Language Server Protocol - `agni-lsp`)** :
  - [ ] Autocomplétion intelligente des mots-clés sanskrits et latins.
  - [ ] Affichage de la documentation au survol (*hover*).
  - [ ] Saut à la définition (*Go to definition*).
  - [ ] Diagnostics en temps réel dans VS Code, Neovim, Zed et Helix.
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

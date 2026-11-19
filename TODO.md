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
- [x] **Grammaire & Parsing avancés** :
  - [x] Support complet des fonctions multi-arguments typées (`कार्यम् योग(क: पूर्णाङ्कः, ख: पूर्णाङ्कः) -> पूर्णाङ्कः`).
  - [x] Structures / Enregistrements (`संरचना` / `sanrachana` ou `रूपम्` / `rupam`).
  - [x] Tableaux statiques et dynamiques (`श्रेणी` / `shreni`).
  - [x] Système de modules et d'imports (`आयात` / `aayaata` = `import`).

---

## Phase 2 : Système de Types Statique Explicite & Paradigme Hybride

Agni adopte un **typage statique explicite et rigoureux** : toutes les signatures, structures et interfaces sont typées de façon déclarative et vérifiées avant l'émission de code LLVM, avec inférence locale optionnelle pour le confort de frappe.

- [x] **Typage Statique Explicite (Syntaxe & Notation avec `:`)** :
  - [x] **Variables typées explicitement** : support de la notation `मान नाम: प्रकार = मूल्यम् ;` (ex: `मान वयः: पूर्णाङ्कः = २५ ;` / `mana vayah: purnanka = 25;`).
  - [x] **Contrats de fonctions typés** : les paramètres et valeurs de retour de fonctions peuvent spécifier leur type avec `:` et `->` (`कार्यम् योग(क: पूर्णाङ्कः, ख: पूर्णाङ्कः) -> पूर्णाङ्कः`).
  - [x] **Champs de structures strictement typés** : les membres de `रूपम्` doivent déclarer leur type sans ambiguïté.
  - [x] **Inférence locale de confort** : pour les variables locales simples, le type peut être omis si la valeur d'initialisation est sans équivoque (`मान x = १०;` infère `पूर्णाङ्कः`).

- [x] **Vérificateur de Types Statique (*TypeChecker Pass* & Typed AST)** :
  - [x] Construction d'un AST typé (*Typed AST*) entre l'étape de parsing et le codegen LLVM.
  - [x] Vérification stricte des types dans les opérations arithmétiques, comparaisons et retours de fonctions (rejet immédiat de toute incohérence à la compilation).
  - [x] Émission de messages d'erreurs de typage explicites et pédagogiques (ex: *« Incohérence de type à la ligne X : attendu 'पूर्णाङ्कः', trouvé 'वाक्यम्' »*).
  - [x] Exportation des informations de types vers `agni-lsp` pour l'affichage au survol (*hover*), l'autocomplétion contextuelle et le refactoring sécurisé.

- [x] **Types primitifs complets** :
  - [x] `पूर्णाङ्कः` / `purnanka` (Entier 64-bit).
  - [ ] Entiers dimensionnés : `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`.
  - [x] Nombres flottants : `दशांशः` / `dashamsha` (`f32`, `f64`).
  - [x] Booléens stricts : `सत्यम्` (`true`) / `मिथ्या` (`false`).
  - [x] Caractères et chaînes sécurisées : `वाक्यम्` / `vakyam` (`String` UTF-8 sur Goose Data Stack).
  - [x] Opérateurs logiques booléens stricts : `||` (OU logique) et `&&` (ET logique).

- [x] **Modélisation Orientée Objet (Structures & Traits/Dharma)** :
  - [x] **Structures de données (`रूपम्` / `Rūpam`)** : définition de types avec champs nommés et constructeurs.
  - [x] **Traits / Interfaces (`धर्मः` / `Dharmaḥ`)** : spécification de contrats de méthodes définissant le comportement d'un objet.
  - [x] **Implémentation de méthodes (`साधयति` / `Sādhayati`)** : attachement de méthodes aux structures (`Type sadhayati Dharma { ... }`).
  - [x] **Référence à l'instance courante (`इदम्` / `Idam` = `self`/`this`)** : accès direct aux champs via `इदम्.champ`.
  - [ ] **Visibilité & Encapsulation** : `गुप्‍त` / `gupta` (privé) et `प्रकट` / `prakata` (public).

- [x] **Paradigme Fonctionnel (Immutabilité, Lambdas & HOF)** :
  - [ ] **Fonctions de premier ordre & Fermetures (`विधिः` / `Vidhiḥ` ou `(x) => expr`)** : les fonctions peuvent être passées en paramètres et stockées dans des variables.
  - [x] **Immutabilité par défaut** : les variables déclarées avec `मान` sont immuables ; mot-clé explicite pour la mutabilité (`परिवर्त्य` / `parivartya`).
  - [x] **Filtrage par motif exhaustif (`परीक्ष` / `Parīkṣa` = `match`)** : déconstruction déclarative de données et structures.

- [x] **Types algébriques & Élimination des Nulls** :
  - [x] Enums avec données associées (`जाति` / `Jāti`).
  - [x] Type Option sécurisé : `अस्ति(valeur)` / `Asti` vs `शून्यम्` / `Shunyam` (éradication totale des `NullPointerException`).
  - [x] Type Résultat : `सफलम्(valeur)` / `Safalam` vs `दोषः(erreur)` / `Doshah` pour la gestion des erreurs typées.

- [ ] **Inférence de types & Contrôle sémantique** :
  - [ ] Inférence locale automatique du type des variables et lambdas.
  - [ ] Détection des variables non initialisées et du code mort.
  - [ ] Vérification de l'exhaustivité des motifs dans les blocs `परीक्ष`.

---

## Phase 3 : Modèle de Mémoire & Runtime (Style Goose : Data Stacks & Bump Pointer)

Agni adopte le modèle architectural de **Goose** : allocation ultra-rapide par pointeur glissant (*pointer bump*) sur des piles de données gérées par le compilateur, avec libération instantanée par scope, sans Garbage Collector et sans la complexité des durées de vie manuelles de Rust.

- [x] **Architecture des Piles de Données (*Data Stacks*)** :
  - [x] Réservation d'une zone contiguë de mémoire par thread / coroutine (*Data Stack* 64 Mo).
  - [x] **Allocation par incrément de pointeur (*Pointer Bump*)** : allouer un tableau ou une chaîne consiste en une simple addition sur le pointeur de pile (quelques cycles CPU, zéro appel système `malloc`).
  - [x] **Libération instantanée par Scope (`क्षेत्रम्` / `Kshetram`)** : à la sortie d'un bloc de portée, le pointeur de pile revient à sa valeur initiale, libérant instantanément tous les objets alloués en une seule instruction processeur (pas de destructeurs récursifs lents).
- [ ] **Sécurité mémoire inférée sans annotations (Zéro Borrow Checker complexe)** :
  - [x] Analyse d'échappement statique (*Escape Analysis*) : le compilateur détecte à la compilation les assignations et push (योजय) qui font échapper une allocation de क्षेत्र (littéral de श्रेणी, concaténation de वाक्यम्), en inférant l'objet racine de chaque référence — avec fraîcheur interprocédurale par point fixe (un appel à une fonction dont un retour alloue compte comme allocation au niveau courant).
  - [x] Promotion ou copie automatique vers la pile appelante lors d'un retour (`प्रतिगच्छ`) d'une श्रेणी ou d'un वाक्यम् : la valeur est copiée au niveau d'entrée de la fonction avant le `ret` (rollback des `क्षेत्र` de la fonction puis réallocation au niveau appelant), garantissant l'absence totale de pointeurs pendants (*dangling pointers*).
  - [x] Aucune annotation manuelle de durée de vie requise pour le développeur (aucun `'a`, aucun `Pin`, aucun `Arc<Mutex<...>>`).
- [x] **Structures de données plates et contiguës (*Inline / Flat Layout*)** :
  - [x] Organisation contiguë en mémoire des chaînes et tableaux (`श्रेणी` / `shreni`).
  - [x] Chaînes dynamiques UTF-8 et tableaux redimensionnables stables sur la pile de données.
  - [x] **Push dynamique (`योजय` / `yojaya` / `push`)** : extension en place au sommet de la pile de données par simple *pointer bump* (O(1)), recopie automatique si le tableau n'est pas au sommet, et protection anti-corruption par suivi des marques de scopes actifs (panique explicite si la `श्रेणी` précède un `क्षेत्र` actif). Littéral vide `[]` accepté avec annotation `श्रेणी[T]` pour construire dynamiquement.
- [x] **Gestion des erreurs d'exécution (Panics & Crashes)** :
  - [x] Détection du débordement arithmétique (*integer overflow*) en mode Debug (intrinsics LLVM `s*.with.overflow` + gardes division, activés par `--debug` ou `-O 0`).
  - [x] Vérification automatique des bornes de tableaux (*bounds checking*).
  - [x] Émission de Stack Traces et messages de panique explicites (`🔥 [अग्नि-प्रमाद / Agni Panic]`).

---

## Phase 4 : Concurrence Structurée & Contextes

Modèle moderne de fibres et coroutines inspiré de Kotlin, permettant l'asynchronisme sans blocage et la communication par canaux CSP.

- [x] **Coroutines légères & Tâches asynchrones** :
  - [x] Primitives asynchrones :
    - [x] `असमकालिक { ... }` / `asamakalika` : lance une tâche asynchrone concurrente (pthread / fibre).
    - [x] `प्रतीक्षस्व(job)` / `pratikshasva` : suspend / attend le résultat d'une coroutine (`await`).
    - [x] `समर्पण()` / `samarpana` : cède le CPU à d'autres tâches (`sched_yield`).
    - [x] `विराम(ms)` / `virama` : mise en sommeil / suspension temporelle sans blocage.
- [x] **Communication par canaux (`नाडी` / `Nadi` = Channels CSP)** :
  - [x] Canaux thread-safe à passage de messages sans mémoire partagée.
  - [x] Primitives d'émission et de réception :
    - [x] `नाडी_नवीन(क्षमता)` / `nadi_new(cap)` : création de canaux tamponnés (*ring-buffer*).
    - [x] `प्रेषय(नाडी, मूल्यम्)` / `preshaya` : envoi de message dans le canal.
    - [x] `स्वीकुरु(नाडी)` / `svikuru` : réception de message bloquante / synchronisée.

---

## Phase 5 : Backend LLVM & Optimisations Industrielles

Exploiter toute la puissance du moteur LLVM pour générer du code machine de classe mondiale.

- [x] **Pipeline LLVM de base** : Génération `.ll` -> Assemblage `llc` -> Liaison `gcc`.
- [x] **Niveaux d'optimisation (Flags CLI)** :
  - [x] `-O0` : Compilation instantanée pour le développement.
  - [x] `-O1` / `-O2` : Optimisations standards équilibrées.
  - [x] `-O3` : Optimisations agressives (vectorisation SIMD, déroulement de boucles, inlining).
  - [x] `-Os` / `-Oz` : Optimisation de la taille du binaire (embarqué).

---

## Phase 6 : Bibliothèque Standard (*Mūla* / मूल)

Une bibliothèque standard minimale et robuste écrite en Agni et en C.

- [x] **Point d'entrée standard (`std/mula.ag`)** :
  - [x] Importation centralisée des modules E/S, Mathématiques, Système et Chaînes.
- [x] **Module E/S (`std/io.ag`)** :
  - [x] Lecture de fichiers (`सञ्चिका_पठ` / `file_read`).
  - [x] Écriture de fichiers (`सञ्चिका_लिख` / `file_write`).
  - [x] Lecture depuis le terminal (`पठ_पङ्क्ति` / `read_line`).
- [x] **Module Mathématiques (`std/ganita.ag`)** :
  - [x] Racines carrées (`वर्गमूलम्` / `ganita_sqrt`).
  - [x] Puissances (`घातम्` / `ganita_pow`).
  - [x] Valeurs absolues (`परममूल्यम्` / `ganita_abs`).
- [x] **Module Système & Horloge (`std/vyavastha.ag`)** :
  - [x] Horloge milliseconde (`मूल_कालः` / `vyavastha_time_ms`).
  - [x] Pause / sommeil (`मूल_विश्राम` / `vyavastha_sleep`).
  - [x] Cession CPU (`मूल_समर्पण` / `vyavastha_yield`).
- [x] **Module Chaînes UTF-8 (`std/vakya.ag`)** :
  - [x] Longueur de chaîne (`वाक्य_माप` / `string_len`).
  - [x] Recherche de sous-chaîne (`वाक्य_सहित` / `string_contains`).
  - [x] Comparaison de chaînes (`==` et `!=` natifs par valeur).
  - [x] Conversion entier vers chaîne (`वाक्य_अङ्क` / `int_to_string`).

---

## Phase 7 : Outillage Développeur (DX)

Un langage moderne ne peut réussir sans un écosystème d'outils de premier ordre.

- [x] **LSP natif écrit 100% en Agni (`lsp/` - `agni-lsp`) [Projet Dogfooding]** :
  - [x] Point d'entrée `lsp/mukhyam.ag` compilé avec `-O3` en binaire natif `lsp/agni-lsp`.
  - [x] Implémentation du protocole JSON-RPC 2.0 sur `stdin` / `stdout` en Agni.
  - [x] **Autocomplétion bilingue** : suggestion des mots-clés sanskrits (`कार्यम्`, `मान`, `यदि`, etc.) et latins (`karyam`, `mana`, etc.).
  - [x] **Documentation au survol (*Hover*)** : affichage des traductions, explications grammaticales et exemples de code Agni en markdown.
  - [x] **Diagnostics en temps réel** : publication des diagnostics (`textDocument/publishDiagnostics`).
  - [x] Gestion du cycle de vie standard (`initialize`, `shutdown`, `exit`).
  - [x] Extension VS Code minimale (`editors/vscode-agni`) reliant l'éditeur au binaire `agni-lsp`.
- [x] **Linter & Contrôle statique (`agnic check`)** :
  - [x] Commande `agnic check <fichier>` validant instantanément la syntaxe et le typage statique strict sans émission de binaire.

---

## Phase 8 : Qualité, Fuzzing & CI/CD

- [x] **Suite de tests automatisés** :
  - [x] 18 tests unitaires automatisés couvrant le lexer, parser, typechecker, Goose Data Stack, enums, coroutines et bibliothèque standard (`cargo test`).
  - [x] Validation intégrale de la suite d'exemples bilingues (`examples/*.ag`).
- [ ] **Fuzzing continu** :
  - [ ] Fuzz testing avec `cargo-fuzz` sur le parser et le lexer pour s'assurer qu'aucun input Unicode invalide ne fait planter le compilateur (*panic / segfault*).
- [ ] **Pipeline CI/CD (GitHub Actions)** :
  - [ ] Build & Test automatiques sous Linux (Ubuntu), macOS et Windows à chaque commit.
  - [ ] Publication automatique des releases avec binaires précompilés.
- [ ] **Documentation officielle (« The Agni Book »)** :
  - [ ] Tutoriel pas à pas pour les débutants.
  - [ ] Spécification formelle de la grammaire et de la sémantique d'Agni.

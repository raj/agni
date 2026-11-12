# 🕉️ Agni LSP (भाषा-सेवक / Bhāṣā-Sevaka)

**Agni LSP** est le serveur officiel du protocole **Language Server Protocol (LSP)** pour le langage **Agni**, écrit **100% en Agni (`.ag`)**.

---

## 🎯 Pourquoi développer le LSP directement en Agni (*Dogfooding*) ?

Développer les outils du langage dans le langage lui-même est l'épreuve de vérité ultime (*Dogfooding*) pour prouver la maturité d'Agni :
1. **Validation de la bibliothèque standard (*Mūla*)** :
   * E/S standards (`stdin` / `stdout`) pour le protocole JSON-RPC.
   * Manipulation de chaînes UTF-8 et parsing JSON.
   * Collections dynamiques (`Vec`, `HashMap`) pour la table des symboles.
2. **Validation de la gestion mémoire (Goose Data Stacks)** :
   * Chaque requête LSP (ex: `textDocument/completion`) alloue son arbre dans un scope court (`क्षेत्रम्`) et libère instantanément la mémoire à la fin de la réponse.
3. **Validation de la concurrence structurée** :
   * Traitement non-bloquant des requêtes de l'éditeur pendant que le parseur ré-analyse le fichier en arrière-plan.

---

## 🏗️ Architecture du LSP

```
[ Éditeur (VS Code / Neovim / Helix) ]
                 ▲
                 │ JSON-RPC 2.0 (stdin / stdout)
                 ▼
       [ agni-lsp (Écrit en Agni) ]
                 │
                 ├── 1. सन्देश-श्रोता (Message Listener / JSON-RPC)
                 ├── 2. कोश-प्रबन्धक (Document Manager / Cache des fichiers)
                 ├── 3. विश्लेषक (Parser & AST Agni in-memory)
                 └── 4. सेवा-प्रदाता (Service Providers) :
                         ├── पूर्णता (Autocomplete / Completion)
                         ├── व्याख्या (Hover documentation / Sanskrit translations)
                         ├── दोष-प्रदर्शन (Diagnostics & Error reporting)
                         └── परिभाषा-गमन (Go to definition)
```

---

## 📜 Capacités du serveur (LSP Capabilities)

1. **Autocomplétion bilingue** :
   * Suggère les mots-clés en Devanāgarī (`कार्यम्`, `मान`, `यदि`) et en Latin (`karyam`, `mana`, `yadi`).
   * Suggère les chiffres sanskrits (`०..९`).
2. **Survol enrichi (Hover documentation)** :
   * Survoler un mot-clé affiche sa traduction, son rôle grammatical et son équivalent moderne.
3. **Diagnostics en temps réel** :
   * Rapporte les erreurs de syntaxe dès la frappe dans l'éditeur (`textDocument/publishDiagnostics`).
4. **Aller à la définition** :
   * Navigue directement vers la déclaration des fonctions et variables.

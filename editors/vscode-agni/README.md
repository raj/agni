# ⚡ Agni (अग्नि) Extension pour Visual Studio Code

Extension officielle fournissant le support du langage **Agni (अग्नि)** dans Visual Studio Code.

## ✨ Fonctionnalités
- **Coloration syntaxique complète** pour les mots-clés sanskrits (Devanāgarī) et latins.
- **Support des chiffres sanskrits** (`०..९`) et des dandas (`॥`, `।`).
- **Serveur de langage natif (LSP - `agni-lsp`)** :
  - Développé 100% nativement en Agni (`lsp/mukhyam.ag`).
  - Autocomplétion bilingue contextuelle.
  - Documentation au survol (*Hover*) avec extraits de code et explications grammaticales.
  - Validation et diagnostics en temps réel.

## Publication (mainteneur)

La publication sur le VS Code Marketplace et Open VSX requiert les
identifiants du publisher `agni-lang` (non stockés dans le dépôt) :

```sh
cd editors/vscode-agni
npx @vscode/vsce package          # produit vscode-agni-0.1.0.vsix
npx @vscode/vsce publish          # VS Code Marketplace (PAT requis)
npx ovsx publish vscode-agni-0.1.0.vsix   # Open VSX
```

Une installation manuelle depuis le `.vsix` (`code --install-extension`)
fonctionne sans compte.


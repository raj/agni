# ⚡ Agni (अग्नि) Extension pour Visual Studio Code

Extension officielle fournissant le support du langage **Agni (अग्नि)** dans Visual Studio Code.

## ✨ Fonctionnalités
- **Coloration syntaxique complète** pour les mots-clés sanskrits (Devanāgarī) et latins.
- **Support des chiffres sanskrits** (`०..९`) et des dandas (`॥`, `।`).

## Serveur de langage (LSP)

Cette extension ne fournit que la coloration syntaxique et la configuration
de la langue : elle n'embarque aucun client LSP. Le serveur de langage est
`agnic lsp` (stdio, JSON-RPC) — diagnostics, survol, définition, complétion,
renommage. Branchez-le depuis un éditeur doté d'un client LSP générique,
par exemple :

- **Helix** (`~/.config/helix/languages.toml`) :

  ```toml
  [[language]]
  name = "agni"
  scope = "source.agni"
  file-types = ["ag"]
  language-server = { command = "agnic", args = ["lsp"] }
  ```

- **Emacs (eglot)** : `(add-to-list 'eglot-server-programs '("\.ag\'" . ("agnic" "lsp")))`

Pour VS Code, un client dédié (`vscode-languageclient`) reste à écrire —
voir le TODO, phase éditeurs.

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


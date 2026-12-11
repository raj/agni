# tree-sitter-agni

Grammaire [Tree-sitter](https://tree-sitter.github.io/tree-sitter/) pour le
langage Agni — coloration syntaxique dans Neovim, Helix et Zed (et, à terme,
GitHub/Linguist). Elle couvre les mots-clés bilingues (Devanāgarī et latin),
les types, les littéraux (dont les chiffres devanāgarī `०-९` et les dandas
`।`/`॥`), les commentaires et les opérateurs.

## Installation

```sh
cd editors/tree-sitter-agni
npm install           # installe tree-sitter-cli en devDependency
npx tree-sitter generate
npx tree-sitter highlight ../../examples/namaste.ag
```

Puis déclarez le parseur dans votre éditeur, par exemple pour Neovim
(nvim-treesitter) en pointant la grammaire sur ce dossier, ou pour Helix
dans `languages.toml` :

```toml
[[grammar]]
name = "agni"
source = { path = "/chemin/vers/agni/editors/tree-sitter-agni" }
```

Le parseur généré (`src/parser.c`) est produit par `tree-sitter generate` ;
la grammaire (`grammar.js`) vise l'indexation et le surlignage — le
compilateur (`agnic`) reste l'autorité syntaxique et sémantique.

# Le livre Agni

Version longue et pédagogique de la documentation : concepts communs,
modèle mémoire, concurrence structurée, bibliothèque standard — dans
l'esprit du *Rust Book* (un chapitre par concept, des programmes complets
à chaque étape).

La description exhaustive du langage reste dans
[`docs/reference.html`](../docs/reference.html) ; le parcours rapide est
dans [`docs/tutoriel.md`](../docs/tutoriel.md). Le mécanisme de
récupération de pile du chapitre 8 est détaillé dans
[`docs/PLAN_CORR_PILE_PAR_APPEL.md`](../docs/PLAN_CORR_PILE_PAR_APPEL.md).

## Construire / lire

```shell
cargo install mdbook        # une fois
mdbook build book/          # génère book/book/ (ignoré par git)
mdbook serve book/          # serveur local de prévisualisation
```

La sortie de build (`book/book/`) est ignorée par git : seuls les sources
Markdown de `book/src/` sont versionnés.

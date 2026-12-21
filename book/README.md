# Le livre Agni — अग्नि पुस्तक

Version longue et pédagogique de la documentation : concepts communs,
modèle mémoire, concurrence structurée, bibliothèque standard — dans
l'esprit du *Rust Book* (un chapitre par concept, des programmes complets
à chaque étape).

Le livre est disponible en trois langues :

| Édition | Dossier | Configuration |
| :--- | :--- | :--- |
| 🇫🇷 Français (originale) | `book/` | `language = "fr"` |
| 🇬🇧 English | `book/en/` | `language = "en"` |
| 🇮🇳 हिन्दी | `book/hi/` | `language = "hi"` |

Les trois éditions partagent les mêmes exemples : les blocs de code `agni`
sont identiques octet pour octet (seuls les commentaires sont traduits),
et les mêmes noms de fichiers pour que le `SUMMARY.md` reste aligné.

La description exhaustive du langage reste dans
[`docs/reference.html`](../docs/reference.html) ; le parcours rapide est
dans [`docs/tutoriel.md`](../docs/tutoriel.md). Le mécanisme de
récupération de pile du chapitre 8 est détaillé dans
[`docs/PLAN_CORR_PILE_PAR_APPEL.md`](../docs/PLAN_CORR_PILE_PAR_APPEL.md).

## Construire / lire

```shell
cargo install mdbook        # une fois

mdbook build book/          # édition française
mdbook build book/en        # édition anglaise
mdbook build book/hi        # édition hindi

mdbook serve book/          # serveur local de prévisualisation (fr)
```

Les sorties de build (`book/book/`, `book/en/book/`, `book/hi/book/`)
sont ignorées par git : seuls les sources Markdown (`src/`) sont
versionnés.

## Vérifier les exemples

Tous les blocs `agni` du livre sont testables avec `agnic check` ; les
fragments volontairement partiels (extraits pédagogiques sans fonction
englobante) s'ensevelissent dans `karyam mukhyam() -> purnanka { … }`.

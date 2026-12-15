# 2. Bien démarrer

## 2.1. Compiler le compilateur

Le compilateur `agnic` est écrit en Rust. Pour le construire depuis les
sources du dépôt :

```shell
cargo build --release
./target/release/agnic --version
```

Il lui faut ensuite trois outils au moment de produire un binaire
natif : `llc` (assemble le LLVM IR) et `gcc` (lie avec le runtime C
embarqué), plus le répertoire `std/` de la bibliothèque standard.
`agnic toolchain` diagnostique tout cela d'un coup (section 2.4).

Le dépôt contient aussi des exemples prêts à lancer dans `examples/` —
chacun existe en devanāgarī et en latin (`ankani.ag`, `ankani_latin.ag`,
…).

## 2.2. Bonjour, अग्नि

Créez un fichier `bonjour.ag` :

```agni
karyam mukhyam() -> purnanka {
    mudraya("नमस्ते, अग्नि !\n");
    mudraya("fib(10) = %ld\n", fib(10));
    pratigaccha 0;
}

karyam fib(n: purnanka) -> purnanka {
    yadi (n < 2) { pratigaccha n; }
    pratigaccha fib(n - 1) + fib(n - 2);
}
```

Le point d'entrée est `karyam mukhyam()` (ou `main`) : il rend un
`purnanka` (un entier 64 bits signé), qui devient le code de sortie du
processus. `mudraya` est le `printf` typé d'Agni : le format est une
chaîne littérale, et le compilateur vérifie chaque spécification contre
l'argument correspondant (chapitre 3, section 3.4 et chapitre 10).

Lancez-le :

```shell
agnic run bonjour.ag
```

```text
नमस्ते, अग्नि !
fib(10) = 55
```

La même chose en devanāgarī — les deux écritures sont le même langage,
jusque dans une même expression :

```agni
कार्यम् मुख्यम्() -> पूर्णाङ्कः {
    मुद्रय("नमस्ते, अग्नि !\n");
    प्रतिगच्छ ० ।
}
```

## 2.3. `compile`, `run`, `check`

Trois sous-commandes couvrent l'essentiel du quotidien :

```shell
agnic run bonjour.ag              # compile en mémoire et exécute
agnic run bonjour.ag -- arg1 arg2 # arguments du programme (lus par args())
agnic compile bonjour.ag -o bonjour
./bonjour
agnic check bonjour.ag            # syntaxe + typage + échappement, sans binaire
```

`compile` produit un binaire natif via `llc` + `gcc` ; `-O 0|1|2|3|s|z`
choisit le niveau d'optimisation (défaut : 2) ; `--emit-llvm` conserve le
`.ll` intermédiaire — très utile pour comprendre ce que le compilateur a
généré, et pour vérifier qu'un mécanisme est (ou n'est pas) dans le code.
`--debug` (implicite à `-O0`) active les contrôles d'overflow et les
marqueurs de position.

`run` ajoute `--jit` (exécution via `lli`, ni `llc` ni lien) et `--debug`.

## 2.4. Diagnostiquer son environnement

```shell
agnic toolchain
```

affiche les outils trouvés (`llc`, `gcc`), le répertoire de la
bibliothèque standard résolu et leurs versions. C'est le premier réflexe
quand une compilation échoue pour une raison obscure : un `llc` absent,
un `std/` introuvable.

La compilation par défaut suppose `llc` et `gcc` dans le `PATH` ; le
runtime C est embarqué dans le binaire d'`agnic` et écrit dans un
temporaire au moment du lien. La bibliothèque standard se résout dans
`AGNI_STD_DIR` si elle est définie, sinon dans le `std/` des sources du
compilateur (voir chapitre 13).

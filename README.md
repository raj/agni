# 🔥 Agni (अग्नि)

**Agni** est un langage de programmation inspiré de la rigueur formelle et linguistique du **sanskrit**, écrit en **Rust** et compilé directement en **code machine natif (ELF 64-bit)** via **LLVM**.

Le mot sanskrit *Agni* (`अग्नि`) symbolise le feu sacré, la vitesse et l'énergie motrice : votre code source est directement transformé en binaire natif rapide et autonome.

> 📖 **Documentation** : la [référence complète du langage](docs/reference.html) (types, opérateurs, tableaux, structures, enums, mémoire, concurrence, stdlib) est disponible dans `docs/reference.html`.

---

## 🌟 Caractéristiques

- ⚡ **Compilation 100% Native** : Génère du LLVM IR (`.ll`), assemblé par `llc` et lié par `gcc` en un exécutable binaire autonome.
- 🕉️ **Bilingue Devanāgarī / Latin** : Vous pouvez programmer en écriture indienne authentique (`कार्यम्`, `मुद्रय`) ou en translittération latine (`karyam`, `mudraya`).
- 🔢 **Nombres sanskrits & occidentaux** : Supporte à la fois les chiffres devanāgarī (`०`, `१`, `२`, ...) et les chiffres standards (`0`, `1`, `2`, ...).
- 📜 **Ponctuation sanskrite** : Supporte les doubles dandas sanskrits (`॥` ou `।`) aussi bien que les points-virgules standards (`;`).

---

## 📖 Dictionnaire des mots-clés

| Mot-clé Devanāgarī | Latin (IAST) | Rôle | Équivalent Rust / C |
| :--- | :--- | :--- | :--- |
| **`कार्यम्`** | `karyam` | Déclaration de fonction | `fn` / `function` |
| **`मुख्यम्`** | `mukhyam` | Point d'entrée | `main` |
| **`पूर्णाङ्कः`** | `purnanka` | Type entier (64-bit) | `i64` / `long long` |
| **`दशांशः`** | `dashamsha` | Type flottant (double 64-bit) | `f64` / `double` |
| **`शून्यम्`** | `shunyam` | Type vide | `void` / `()` |
| **`मान`** | `mana` | Déclaration de variable | `let` |
| **`यदि`** | `yadi` | Condition | `if` |
| **`तर्हि`** | `tarhi` | Alors (optionnel) | `{` |
| **`अन्यथा`** | `anyatha` | Sinon | `else` |
| **`यावत्`** | `yavat` | Boucle tant que | `while` |
| **`प्रतिगच्छ`** | `pratigaccha` | Retour de valeur | `return` |
| **`मुद्रय`** | `mudraya` | Affichage standard | `printf` |
| **`सत्यम्`** | `satyam` | Vrai / Type booléen | `true` / `bool` |
| **`मिथ्या`** | `mithya` | Faux | `false` |

---

## 🚀 Exemple de code

### En Devanāgarī (`examples/namaste.ag`)

```text
// namaste.ag - Premier programme en Agni
कार्यम् मुख्यम्() -> पूर्णाङ्कः {
    मुद्रय("नमस्ते जगत् ! अग्निः प्रज्वलति ॥\n") ;

    मान क = १० ;
    मान ख = २५ ;
    मान योगः = क + ख ;

    मुद्रय("क = %ld, ख = %ld\n", क, ख) ;
    मुद्रय("योगः (क + ख) = %ld\n", योगः) ;

    यदि (योगः > ३०) {
        मुद्रय("योगः ३० तः अधिकः अस्ति !\n") ;
    } अन्यथा {
        मुद्रय("योगः न्यूनः अस्ति.\n") ;
    }

    प्रतिगच्छ ० ;
}
```

---

## 🛠️ Installation & Compilation

```bash
# Compiler le compilateur agnic
cargo build --release

# L'exécutable se trouve dans target/release/agnic
```

---

## 💻 Utilisation de `agnic`

### 1. Compiler en binaire natif
```bash
./target/release/agnic compile examples/namaste.ag -o namaste
./namaste
```

### 2. Compiler et conserver le code LLVM IR intermédiaire (`.ll`)
```bash
./target/release/agnic compile examples/namaste.ag -o namaste --emit-llvm
cat namaste.ll
```

### 3. Exécuter directement un script
```bash
./target/release/agnic run examples/ganita.ag
```

# 🔥 Agni (अग्नि)

**Agni** est un langage de programmation inspiré de la rigueur formelle et linguistique du **sanskrit**, écrit en **Rust** et compilé directement en **code machine natif (ELF 64-bit)** via **LLVM**.

Le mot sanskrit *Agni* (`अग्नि`) symbolise le feu, l'impulsion et la transformation : votre code source est compilé directement en binaire natif autonome. Agni rend hommage au sanskrit comme **patrimoine linguistique** et à **Pāṇini** comme pionnier des grammaires formelles — un choix culturel et esthétique, sans aucune revendication de supériorité technique sur d'autres langues (voir la [FAQ](FAQ.fr.md) · [English FAQ](FAQ.md)).

> 📖 **Documentation** : la [référence complète du langage](docs/reference.html) (types, opérateurs, tableaux, structures, enums, mémoire, concurrence, stdlib, [guide de saisie du devanāgarī](docs/reference.html#d)) est disponible dans `docs/reference.html`.

---

## 🌟 Caractéristiques

- ⚡ **Compilation 100% Native** : Génère du LLVM IR (`.ll`), assemblé par `llc` et lié par `gcc` en un exécutable binaire autonome.
- 🔤 **Bilingue Devanāgarī / Latin** : Vous pouvez programmer en écriture indienne authentique (`कार्यम्`, `मुद्रय` — voir le [guide de saisie](docs/reference.html#d)) ou en translittération latine (`karyam`, `mudraya`).
- 🔢 **Nombres sanskrits & occidentaux** : Supporte à la fois les chiffres devanāgarī (`०`, `१`, `२`, ...) et les chiffres standards (`0`, `1`, `2`, ...).
- 📜 **Ponctuation sanskrite** : Le danda `।` et le double danda `॥` terminent une instruction exactement comme `;` (`मान क = १० ॥`, `मुद्रय("%ld\n", क)॥`).
- 🧱 **Types de valeur** : Les structures (`रूपम्`) et enums (`जाति`) sont copiés à l'affectation, au passage en paramètre et au retour ; les champs de type structure sont embarqués par valeur.
- 🧵 **Concurrence structurée** : Tâches `असमकालिक` jointes automatiquement en fin de portée, poignées typées `प्रतिज्ञा` / `pratijna`, canaux typés `नाडी` / `nadi`.
- 🧭 **Diagnostics** : chaque erreur donne le fichier, la ligne et la colonne, un extrait du code souligné et, quand deux endroits sont en cause, une annotation secondaire (type de chaque opérande, « déclarée ici »).
- 🔢 **Entiers dimensionnés** : `i8`…`u64` et `f32`, arithmétique à la largeur du type, conversions explicites `as` (vérifiée en `--debug`) et `as!` (troncature).
- 🧩 **Généricité** : Fonctions, méthodes, `रूपम्<T>`, `जाति<T>` et `साधयति` génériques, paramètres polymorphes non typés, monomorphisation statique sans coût, et types standards `Option<T>` / `Result<T, E>` (voir [`examples/vikalpa_latin.ag`](examples/vikalpa_latin.ag)).
- 🛡️ **Sûreté** : Division par zéro → panic Agni explicite (même en mode optimisé), formats de `मुद्रय` vérifiés à la compilation, analyse d'échappement statique de la pile de données.

---

## 📜 Pāṇini et l'héritage des grammaires formelles

Au Vᵉ–IVᵉ siècle av. J.-C., le grammairien **Pāṇini** formalisa le sanskrit dans l'*Aṣṭādhyāyī* au moyen d'environ 4 000 règles concises (*sūtras*) combinant méta-règles, abréviations symboliques et dérivations récursives. Dans l'histoire des sciences, cette grammaire générative anticipe par bien des aspects les systèmes formels modernes utilisés pour décrire les langages de programmation (à tel point que la notation BNF est parfois rapprochée sous le nom de *Pāṇini–Backus Form*). En donnant à un compilateur moderne des mots-clés sanskrits — sans aucune obligation de clavier devanāgarī — Agni salue ce jalon scientifique autant que la langue qui l'a porté (détails dans la [FAQ](FAQ.fr.md)).

---

## 📐 Règles essentielles

- **Paramètres et polymorphisme** : les signatures de `धर्म` exigent `nom: type`. Dans les fonctions (`कार्यम्`) et méthodes (`साधयति`), `nom: type` fixe le type et un paramètre sans `:` est automatiquement polymorphe (`karyam eq(a, b) -> satyam`). Le type de retour suit `->` ; `->` est refusé pour un paramètre ou une variable (`मान x: purnanka = 1 ;`).
- **Généricité** : `<T>` sur fonctions, `रूपम्<T>`, `जाति<T>`, `साधयति Type<T>` ; inférence des arguments de type et détection de spécialisation infinie ; `std/mula.ag` fournit `Option<T>` et `Result<T, E>`.
- **Retours multiples** : `-> T1, T2` puis `मान a, b = f() ;` (ou `_` pour ignorer une valeur). Les types viennent de la signature ; les valeurs rendues se limitent aux scalaires, `रूपम्` et `जाति` (N6).
- **Constantes globales** : `नित्यम्` / `const N = expr ;` (valeur constante évaluée à la compilation, type déductible).
- **Alias de type** : `प्रकार` / `type N = T ;` (résolution récursive, cycles détectés).
- **Assertion** : `निश्चयम्` / `assert(cond)` ; panique avec la position si la condition est fausse.
- **Tailles** : `मात्रा` / `sizeof(T)` et `विस्थापनम्` / `offsetof(T, champ)` ; constantes de compilation (`पूर्णाङ्कः`).
- **Assignations composées** : `+=`, `-=`, `*=`, `/=`, `%=`, `&=`, `|=`, `^=`, `<<=`, `>>=` et `++` / `--` en instruction.
- **Suggestions** : un identifiant inconnu propose le nom le plus proche (« Voulez-vous dire… »).
- **Littéraux** : `1e5`, `2.5e-3`, `१e३` sont des flottants (`दशांशः`) ; un exposant sans chiffres est une erreur. Hexadécimal `0xFF`, séparateurs `_` (`1_000_000`) et littéraux caractère (`'A'` vaut 65) sont acceptés. `-9223372036854775808` (i64::MIN) s'écrit directement ; au-delà de `i64::MAX` et jusqu'à `u64::MAX`, un littéral est une constante `u64`. Un échappement inconnu (`\x`) ou un `/*` non fermé est une erreur avec position.
- **Joker** : `_ => { … }` capture toutes les variantes restantes d'un `परीक्ष` / `pariksha` (sur un entier, il est obligatoire pour l'exhaustivité).
- **Boucles** : `यावत्` (tant que) et `प्रति i अनु …` (intervalle `0..n` / `0..=n`, entier nu ou `श्रेणी`). La variable de boucle est immuable et limitée au corps ; le parcours d'une `श्रेणी` recopie chaque élément.
- **Expressions** : un bloc `{ … }` rend sa dernière expression (sans `;`), `यदि … अन्यथा …` et `परीक्ष` sont des expressions (un bras de `परीक्ष` peut être une expression seule). Un `यदि` sans `अन्यथा` n'a pas de valeur ; un bras terminé par `प्रतिगच्छ`, `त्यज` ou `पुनः` n'en rend pas non plus.
- **Immuabilité** : `मान` / `mana` déclare une variable non réaffectable ; une variable qu'on modifie se déclare avec `परिवर्त्य` / `parivartya`. L'immuabilité est superficielle : les champs et les éléments d'une variable `मान` restent modifiables.
- **Précédence (style Rust)**, du plus fort au plus faible : unaire `-` `~` `!` › `* / %` › `+ -` › `<< >>` › `&` › `^` › `|` › comparaisons `== != < <= > >=` › `&&` › `||`. Donc `x & 1 == 1` vaut `(x & 1) == 1`, `-a * b` vaut `(-a) * b`, et les comparaisons ne s'enchaînent pas (`a < b < c` est une erreur de syntaxe).
- **Imports** : un chemin relatif est résolu depuis le fichier qui importe ; un chemin `std/…` désigne la bibliothèque standard (`$AGNI_STD_DIR`, sinon le dossier `std/` du dépôt). Pas de dépendance au répertoire courant.
- **Noms réservés** : une fonction utilisateur ne peut pas redéfinir une fonction native (`वर्गमूलम्`, `sanchika_patha`, `parse_int`…, tous alias confondus).
- **Nombres** : l'arithmétique se fait à la largeur des opérandes (`u8 + u8` est une addition sur 8 bits, qui boucle). Un littéral prend le type de l'autre opérande s'il y tient. S'élargissent implicitement : entier vers entier plus large de même signe, `f32` vers `f64`, tout entier vers un flottant. Pour le reste : `x as T` (vérifié en `--debug`) ou `x as! T` (troncature).
- **`मुद्रय` / `mudraya`** : le format est une chaîne littérale ; `%d %ld %x…` ⇐ entier ou booléen, `%f %e %g…` ⇐ flottant, `%s` ⇐ chaîne, `%%` ; `*`, `%n`, `%p` interdits ; nombre d'arguments exact.

---

## 📖 Dictionnaire des mots-clés

| Mot-clé Devanāgarī | Latin (IAST) | Rôle | Équivalent Rust / C |
| :--- | :--- | :--- | :--- |
| **`कार्यम्`** | `karyam` | Déclaration de fonction | `fn` / `function` |
| **`मुख्यम्`** | `mukhyam` | Point d'entrée | `main` |
| **`पूर्णाङ्कः`** | `purnanka` | Type entier (64-bit) | `i64` / `long long` |
| **`दशांशः`** | `dashamsha` | Type flottant (double 64-bit) | `f64` / `double` |
| **`शून्यम्`** | `shunyam` | Type vide | `void` / `()` |
| **`मान`** | `mana` | Déclaration de variable immuable | `let` |
| **`परिवर्त्य`** | `parivartya` | Déclaration de variable réassignable | `var` |
| — | `i8`…`u64`, `f32` | Entiers dimensionnés, flottant simple précision | les types éponymes |
| — | `as`, `as!` | Conversion explicite (vérifiée en `--debug`, jamais vérifiée) | `as` / `as` |
| **`यदि`** | `yadi` | Condition | `if` |
| **`तर्हि`** | `tarhi` | Alors (optionnel) | `{` |
| **`अन्यथा`** | `anyatha` | Sinon | `else` |
| **`यावत्`** | `yavat` | Boucle tant que | `while` |
| **`प्रति`** | `prati` | Boucle sur intervalle / collection | `for` |
| **`अनु`** | `anu` | « dans » : itérable d'une boucle `प्रति` | `in` |
| **`प्रतिगच्छ`** | `pratigaccha` | Retour de valeur | `return` |
| **`मुद्रय`** | `mudraya` | Affichage standard | `printf` |
| **`सत्यम्`** | `satyam` | Vrai / Type booléen | `true` / `bool` |
| **`मिथ्या`** | `mithya` | Faux | `false` |
| **`रूपम्`** / **`जाति`** | `rupam` / `jati` | Structure / enum (par valeur) | `struct` / `enum` |
| **`परीक्ष`** | `pariksha` | Filtrage par motif (joker `_`) | `match` |
| **`असमकालिक`** | `asamakalika` | Tâche asynchrone (jointe en fin de portée) | `thread::scope` + `spawn` |
| **`प्रतीक्षस्व`** | `pratikshasva` | Attente du résultat d'une tâche | `.join()` / `await` |
| **`प्रतिज्ञा`** | `pratijna` / `task` | Type poignée de tâche | `ScopedJoinHandle` |
| **`नाडी`** | `nadi` | Type canal d'entiers | `Sender` / `Receiver` |
| **`आयात`** | `aayaata` / `import` | Import de module | `mod` / `#include` |
| **`नित्यम्`** | `nityam` | Constante globale évaluée à la compilation | `const` |
| **`प्रकार`** | `prakara` | Alias de type | `type` |
| **`निश्चयम्`** | `nishchayam` | Assertion | `assert` |
| **`मात्रा`** | `matra` | Taille d'un type en octets | `sizeof` |
| **`विस्थापनम्`** | `visthapanam` | Décalage d'un champ de structure | `offsetof` |

---

## 🧵 Exemple : concurrence structurée (voir `examples/concurrency_latin.ag`)

```text
karyam mukhyam() -> purnanka {
    mana ca: nadi = nadi_new(5);              // canal typé
    asamakalika {                             // tâche sans poignée : jointe en fin de portée
        preshaya(ca, 777);                    // 'ca' est capturé par valeur, en lecture seule
    }
    mana t: pratijna = asamakalika {          // tâche avec poignée
        pratigaccha 6 * 7;                    // résultat de la tâche (purnanka)
    };
    mudraya("%ld %ld\n", svikuru(ca), pratikshasva(t));   // 777 42
    pratigaccha 0;
}
```

---

## 🚀 Exemple de code

### En Devanāgarī (`examples/namaste.ag`)

```text
// namaste.ag - Premier programme en Agni
कार्यम् मुख्यम्() -> पूर्णाङ्कः {
    मुद्रय("नमस्ते जगत् ! अग्निः प्रज्वलति ॥\n") ;

    मान क = १० ;
    // Le danda ॥ (ou ।) termine une instruction exactement comme ;
    मान ख = २५ ॥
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
./target/release/agnic run examples/akshara_latin.ag -- un deux   # arguments, lus par args()
./target/release/agnic toolchain                                 # llc, gcc, stdlib : ce qu'agnic trouve
```

### 4. Bibliothèque standard (`std/`)
Les imports `"std/…"` (ex. `आयात "std/mula.ag" ;`) sont résolus dans le dossier `std/` du dépôt, quel que soit le répertoire courant. Pour un binaire `agnic` installé ailleurs, indiquez l'emplacement de la bibliothèque standard :
```bash
AGNI_STD_DIR=/chemin/vers/agni/std agnic run mon_programme.ag
```

### 5. Paquets versionnés (`agnic fetch`) et verrou `agni.lock`
Les imports versionnés (`aayaata mod from "paquet@v1";` ou `"https://…@v1"` / `"git@…@v1"`) sont installés sous `<dir>/.agni-packages/` depuis un registre local (`AGNI_PACKAGES_DIR`, défaut `<dir>/packages`) ou un dépôt git distant (clonage durci : `https`/`ssh` uniquement, configuration et hooks neutralisés, sans sous-modules ni liens symboliques) :
```bash
./target/release/agnic fetch mon_programme.ag                # installe et fige les dépôts distants dans agni.lock
./target/release/agnic fetch --force mon_programme.ag        # réinstalle sans jamais accepter un commit différent
./target/release/agnic fetch --update-lock mon_programme.ag  # accepte explicitement les nouveaux commits et met à jour agni.lock
```
Pour chaque dépendance distante, le commit résolu (`git rev-parse HEAD`, SHA complet) est enregistré dans `<dir>/agni.lock` (JSON déterministe à clés triées, prévu pour être committé). Toute dérive ultérieure d'un tag ou d'une branche distante est refusée (y compris avec `--force`) tant que `--update-lock` n'est pas passé explicitement. Toute dépendance distante transitive non déclarée dans le fichier source racine émet un avertissement sur `stderr` lors de son ajout au verrou. Les paquets du registre local ne sont pas verrouillés et un projet sans import distant ne crée pas d'`agni.lock`.

---

## 🧑‍💻 Développement

```bash
cargo test                                                  # tests unitaires, CLI et de bout en bout
cargo fmt --check && cargo clippy --all-targets -- -D warnings
cargo build --release && benches/run.sh --compare benches/BASELINE.md   # performances, contre la base
fuzz/seed.sh && fuzz/target/release/fuzz_parser -max_total_time=120 fuzz/corpus/fuzz_parser   # fuzzing (mode aveugle)
```

- **Tests** : les programmes de `tests/programs/` sont compilés et exécutés par le harnais de `tests/e2e.rs` — `run/` (sortie exacte, en `-O0` et `-O2`), `fail/` (erreur de compilation attendue), `panic/` (avort en `-O0` et `-O2`), `debug_panic/` (avort avec `--debug` seulement).
- **CI** : [`.github/workflows/ci.yml`](.github/workflows/ci.yml) lance format, clippy, tests et essai du binaire à chaque push ; le fuzzing guidé par la couverture se lance localement via cargo-fuzz (voir [fuzz/](fuzz/)).
- **Contribuer** : [`CONTRIBUTING.md`](CONTRIBUTING.md) · **FAQ** : [`FAQ.fr.md`](FAQ.fr.md) · [`FAQ.md`](FAQ.md)
- **Feuille de route** : [`TODO.md`](TODO.md) (priorités P0 à P3), [`docs/PLAN_P0.md`](docs/PLAN_P0.md), [`docs/PLAN_P1.md`](docs/PLAN_P1.md) et [`docs/PLAN_P1B.md`](docs/PLAN_P1B.md).

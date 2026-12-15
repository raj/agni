# 13. Modules, FFI et bibliothèques

## 13.1. Imports et espaces de noms

L'import se fait avec `आयात` / `aayaata` / `import`, chemin entre
guillemets. Les imports sont dédupliqués, les cycles détectés, et
les noms résolus **une seule fois** sur le programme complet (imports
compris). Un chemin relatif se résout par rapport au répertoire du
fichier qui contient l'import ; un chemin `std/…` désigne la
bibliothèque standard (`AGNI_STD_DIR`, sinon le `std/` des sources du
compilateur) ; un chemin absolu est utilisé tel quel.

```agni
aayaata "std/mula.ag";          // bibliothèque standard
aayaata "outils/ganana.ag";     // relatif au fichier courant
```

Un fichier peut déclarer un **espace de noms** en tête
(`namespace image;`) : ses déclarations y sont rangées, et un autre
fichier les désigne qualifiées (`image::Pixel`). Dans un tel fichier,
un nom nu cherche l'espace courant puis le global ; `::nom` désigne
**l'espace global seulement**.

Le préfixe `गुप्त` / `gupta` rend une déclaration **privée à son fichier**
— fonctions, structures, enums, traits, constantes et fonctions externes
ne sont utilisables que depuis le fichier déclarant. `प्रकट` / `prakata`
/ `pub` marque le public explicite (le défaut est déjà public). Les
champs et méthodes privés d'une structure sont en plus accessibles
depuis les méthodes de cette même structure.

```agni
// module.ag
gupta karyam cache() -> purnanka { pratigaccha 40; }
karyam pubfn() -> purnanka { pratigaccha cache() + 2; }
// importateur : une erreur pour cache(), 42 pour pubfn()
```

## 13.2. Paquets versionnés (`agnic fetch`)

Une forme versionnée existe : `aayaata gfx from "verlib@v1";`. En
résolution locale directe, elle désigne `verlib/gfx.ag` relatif au
fichier important (la version est validée syntaxiquement, ignorée en
résolution). Pour installer depuis un registre :

```shell
agnic fetch prog.ag              # paquets versionnés → .agni-packages/
agnic fetch prog.ag --update-lock
```

Le registre local se trouve dans `AGNI_PACKAGES_DIR` (défaut
`<dir>/packages`) ; la résolution y retombe quand le chemin direct
n'existe pas. Un import distant fige le commit résolu de chaque paquet
dans `agni.lock` (à committer) : un tag ou une branche qui a bougé depuis
est refusé — `--update-lock` accepte explicitement les nouveaux
commits, et une dépendance distante transitive est signalée sur stderr.

Il n'y a **aucun repli sur le répertoire courant** : un programme compile
de la même façon quel que soit l'endroit d'où l'on lance `agnic`. Et
`agnic` est un compilateur local, sans bac à sable : un import lit un
fichier local (`../` et chemins absolus admis) — ne compilez pas un
source d'origine inconnue.

## 13.3. Fonctions externes C (`extern`)

Une fonction C native se déclare au niveau supérieur, **sans corps**, et
s'appelle comme une fonction Agni :

```agni
extern fn strlen(s: vakyam) -> purnanka;
extern "m" {
    fn fmod(x: dashamsha, y: dashamsha) -> dashamsha;
}

karyam mukhyam() -> purnanka {
    mudraya("%ld %f\n", strlen("abc"), fmod(7.5, 2.0));
    pratigaccha 0;
}
```

```text
3 1.500000
```

Le bloc `extern "nom" { … }` ajoute `-lnom` à l'édition de liens, dans
l'ordre de déclaration ; un `extern` isolé suppose une bibliothèque déjà
liée (libc, libm). Le nom déclaré **est** le symbole C : latin ASCII,
déclaré une seule fois, distinct des fonctions Agni, des builtins et des
symboles du runtime.

**Types admis à la frontière.** Les scalaires (`i8`…`u64`, `f32`,
`dashamsha`, `satyam`), `shunyam` en retour, les références `T&`
(pointeur brut vers le désigné), et `vakyam` **en paramètre seulement**
(premier octet, terminé par NUL). Tout agrégat par valeur est refusé —
le compilateur n'abaisse pas un agrégat à l'ABI C : passez un `T&`.
Sont aussi refusés, avec leur raison : `shreni` et tranches (layout et
durée de vie propres à Agni), `जाति` par valeur (`{tag, zone}` propre à
Agni), retours multiples, `नाडी`, `pratijna`, et `vakyam` en retour
(durée de vie d'une chaîne C insuivissable).

**Frontière crue.** Ce que C fait des pointeurs reçus n'est pas analysé :
les règles Agni s'appliquent aux arguments côté appelant, puis C est cru.
Un corps, un `extern` local ou une méthode externe sont refusés.

## 13.4. Exposer Agni à C (`export`, `--shared`)

`export karyam …` expose une fonction Agni à l'ABI C (scalaires et `T&`
seulement), compilée en bibliothèque partagée :

```shell
agnic compile --shared -o libmonprog.so prog.ag
```

Le symbole C est le nom brut (pas de mangling). Une bibliothèque
partagée initialise ses globales par un constructeur
`llvm.global_ctors`, et une fonction `export` appelée depuis un thread
de l'hôte qui n'a jamais vu le runtime initialise ce thread à la demande
(`agni_init` idempotente par thread : pile de données et initialiseurs
de globales du thread). Les globales restent **propres à chaque thread**,
par modèle — un thread C voit sa copie, le `main` la sienne.

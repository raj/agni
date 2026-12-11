# FAQ — Agni (अग्नि)

> 🌍 *Read in [English](FAQ.md) · Documentation : [README](README.md) · [Référence du langage](docs/reference.html)*

---

## Agni n'est-il qu'un langage à mots-clés traduits ?

**En surface, les mots-clés sont nommés en sanskrit ; dans sa conception, non.**

Sur le plan lexical, Agni permet d'écrire tout programme en devanāgarī (`कार्यम्`, `मान`, `यदि`) ou en translittération latine (`karyam`, `mana`, `yadi`), en les mélangeant librement dans un même fichier. Le sanskrit apporte aussi des éléments propres à la syntaxe et à la lisibilité :
- **Ponctuation** : le danda (`।`) et le double danda (`॥`) terminent une instruction au même titre que `;`.
- **Chiffres** : les chiffres devanāgarī (`०`–`९`) coexistent avec les chiffres occidentaux (`0`–`9`).
- **Terminologie et pistes d'évolution** : les concepts puisent dans le lexique grammatical et philosophique sanskrit (`मान` / *māna*, `परिवर्त्य` / *parivartya*, `क्षेत्रम्` / *kshetram*, `साधयति` / *sādhayati*, `परीक्ष` / *parīkṣa*, `प्रतिज्ञा` / *pratijñā*, `नाडी` / *nāḍī*), et la feuille de route prévoit à terme des tables de mots-clés multi-écritures extensibles ([`TODO.md`](TODO.md)).

Sous le capot, Agni n'est ni un préprocesseur ni un habillage autour d'un autre langage :
- **Compilateur natif écrit en Rust → LLVM** : `agnic` analyse le lexique, construit l'AST, vérifie les types, monomorphise les génériques (`<T>`) et produit de l'IR LLVM assemblé par `llc` puis lié par `gcc` avec un runtime C (`runtime/runtime.c`) en exécutable natif ELF 64-bit.
- **Modèle mémoire inspiré de Goose (*Data Stacks*)** : pile de données de 64 Mo isolée par thread avec allocation par incrément de pointeur, libération en une instruction en fin de bloc `क्षेत्रम्`, analyse d'échappement statique interprocédurale, promotion automatique des valeurs au retour (`प्रतिगच्छ`), piles propres pour les tableaux locaux croissants (`श्रेणी`) garantissant un `योजय` en $O(1)$ sans recopie, **sans ramasse-miettes ni annotations manuelles de durées de vie**.
- **Disposition mémoire plate en ligne** : structures (`रूपम्`), enums (`जाति`), tableaux fixes (`T[k]`), tranches zéro-copie (`T[:]`) et captures de tâches vivent à leur taille réelle sans pointeurs cachés ni créneaux uniformes.
- **Sûreté et concurrence structurée** : panics explicites sur division par zéro (dans tous les modes) et sur débordement en `--debug`, tâches `असमकालिक` jointes automatiquement en fin de portée, canaux typés `नाडी`, et un prototype de serveur LSP (`lsp/mukhyam.ag`) écrit en Agni lui-même.

---

## Le mythe : « Le sanskrit est-il la langue idéale pour l'ordinateur / la NASA ? »

**Non. C'est un mythe tenace sur Internet, et Agni ne porte aucune revendication de ce type.**

Cette rumeur vient en général d'un article publié par Rick Briggs en 1985 dans *AI Magazine* (*« Knowledge Representation in Sanskrit and Artificial Intelligence »*), qui étudiait comment l'analyse grammaticale sanskrite classique (notamment les relations sémantiques *kāraka*) pouvait éclairer la représentation des connaissances en traitement automatique des langues. Cet article n'a **jamais** affirmé que la NASA utilisait le sanskrit pour programmer, ni que le sanskrit serait intrinsèquement supérieur pour l'informatique.

Pour Agni, le recours au sanskrit est un **hommage culturel et esthétique** à un patrimoine linguistique majeur et à l'histoire des grammaires formelles — **pas une supériorité technique sur d'autres langues**. La qualité d'un langage de programmation repose sur son système de types, son modèle mémoire et ses diagnostics, pas sur la langue naturelle de ses mots-clés.

---

## Pourquoi Pāṇini ? Quel rapport avec l'informatique formelle ?

Sous l'angle de l'**histoire des sciences**, l'*Aṣṭādhyāyī* (« Les Huit Chapitres », rédigée par **Pāṇini** vers le Vᵉ–IVᵉ siècle av. J.-C.) constitue l'une des plus anciennes **grammaires génératives formelles** connues.

En près de 4 000 aphorismes concis (*sūtras*), Pāṇini décrit la morphologie et la phonologie du sanskrit au moyen d'outils conceptuels très proches de l'informatique théorique et de la compilation moderne :
- des **règles de réécriture contextuelles** hiérarchisées par des méta-règles (*paribhāṣā*) ;
- des **abréviations symboliques (*pratyāhāra*)** désignant des classes de phonèmes de façon compacte ;
- des **dérivations récursives** et l'usage du **morphème zéro (*lopa*)** comme marqueur formel d'élision.

Plusieurs informaticiens et linguistes modernes (dont Noam Chomsky, et autour de la notation de John Backus et Peter Naur) ont souligné cette parenté historique — au point que la notation **BNF** (*Backus–Naur Form*), omniprésente dans la spécification des compilateurs, a parfois été surnommée *Pāṇini–Backus Form* en hommage à son œuvre.

---

## Faut-il installer un clavier devanāgarī pour essayer Agni ?

Non. Chaque mot-clé, fonction native, chiffre et séparateur d'instruction existe en translittération latine exacte (`karyam`, `mana`, `0`–`9`, `;`), et chaque programme dans `examples/` possède sa version `<nom>_latin.ag`. Si vous souhaitez toutefois écrire en devanāgarī, consultez le guide pratique en **[annexe D de `docs/reference.html`](docs/reference.html#d)**.

---

## Pourquoi puis-je rendre une référence vers mon argument, mais pas vers une variable locale ?

Parce que chaque référence a une **racine** — la variable qui possède le stockage visé — et qu'elle ne peut pas survivre à sa racine. Dans `karyam g(b: Boite&) -> purnanka& { pratigaccha &b.v; }`, la racine de `&b.v` n'est pas le paramètre local `b` : l'extraction remonte au travers de la référence, jusqu'à l'objet de l'appelant. Le résumé de `g` dit « racine = argument 0 » et le site d'appel substitue la racine réelle — la référence rendue peut donc légitimement être rangée ou retournée tant que l'objet de l'appelant vit.

À l'inverse, `&x` sur une locale de la fonction a pour racine `x` elle-même, qui meurt au retour : le compilateur refuse, en nommant les deux positions (« référence enracinée à `x`… sa racine est plus courte que la destination (le retour de …) »). La même substitution attrape le cas indirect : rendre `g(&b)` où `b` est une locale d'un `क्षेत्र` est refusé, parce que la racine substituée `b` meurt à la sortie du bloc, avant le retour. Voir la section « Racines et extraction » de la [référence](docs/reference.html#s6-ref-roots).

Notez qu'Agni ne vérifie **pas** l'exclusivité façon Rust : deux références en écriture sur la même racine sont légales. Seules les durées de vie sont contrôlées.

---

## Que peut casser une fonction C appelée via `extern fn` ?

La frontière est **crue côté C, vérifiée côté Agni**. Côté Agni, tout est contrôlé avant l'appel : seuls les types de la vague 1 traversent (scalaires, `T&`, `वाक्यम्` en paramètre), et les règles d'échappement et de capture s'appliquent aux arguments comme pour un appel ordinaire. Côté C, rien n'est analysé : la fonction peut écrire au travers d'un `T&` (y compris corrompre une `रूपम्` si son hypothèse de layout est fausse), lire ou écrire le tampon d'un `वाक्यम्` jusqu'au premier octet nul, conserver un pointeur passé par l'appelant, ou planter le processus. C'est à vous de choisir des signatures dont vous connaissez le contrat.

Ce que C **ne peut pas** faire à travers la signature déclarée : recevoir une poignée Agni forgée (les `श्रेणी`, tranches, `नाडी` et poignées de tâche sont refusées à la frontière), rendre une chaîne dont la durée de vie serait insuivissable (`वाक्यम्` en retour est refusé), ni passer inaperçu auprès de l'éditeur de liens — une bibliothèque absente est une erreur explicite `-l…`, pas un silence. Voir la section « Fonctions externes C » de la [référence](docs/reference.html#s10-ffi).

---

## À quoi sert `T?`, et pourquoi ne puis-je pas déréférencer une référence optionnelle ?

`T?` est une référence qui peut valoir `null` (l'adresse 0) — par exemple « le résultat optionnel d'une recherche » — à coût nul, sans allocation ni discriminant. Le prix de cette liberté : le compilateur refuse tout déréférencement tant que le flot n'a pas prouvé la valeur non nulle. La preuve vient d'une initialisation ou d'un `.=` non nul, d'un test `r != null` (branche vraie), ou d'une sortie abrupte (`si r == null { return … }` prouve le reste). C'est le même principe que les racines : la sûreté est statique et locale au chemin d'exécution, sans annotation de durée de vie. Voir la section « Références optionnelles » de la [référence](docs/reference.html#s6-optref).

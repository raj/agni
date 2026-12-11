# PLAN_P2AC — Module `os` stdlib (volet système de la ligne 342)

Item P2 du TODO (ligne 344) : `args()` (existant), variables
d'environnement, fichiers/répertoires (`exists`, `remove`,
`mkdir`, `read_dir`, E/S binaires), détection de plateforme.
Sous-processus = P3 explicite, hors vague.

## Décisions

- **D1. Fichiers/répertoires via extern libc.** Déclarations
  `extern fn` dans `std/os.ag` : `access` (exists), `remove`,
  `mkdir` (mode 511), enveloppées en `os_exists`/`os_remove`/
  `os_mkdir`. `os_is_dir`/`os_is_file` via helpers runtime
  `agni_os_is_dir/file` (`stat()` en C — les structs `stat` ne
  passent pas la frontière FFI vague 1).
- **D2. Builtins runtime (données composites).** `os_env(nom)`
  (getenv → `vakyam`, vide si absent), `os_read_dir(path)` →
  `shreni[vakyam]` (hors `.`/`..`, ordre du système de fichiers,
  vide si erreur), `os_read_bytes(path)` → `shreni[u8]`
  (binaire sûr, octets NUL compris), `os_write_bytes(path, data)`
  → `purnanka` (1 si tout est écrit), `os_platform()` →
  `vakyam` (`"linux"`/`"macos"`/`"windows"` via le runtime C).
  Helpers C : `agni_env_get`, `agni_os_read_dir`,
  `agni_os_read_bytes`, `agni_os_write_bytes`,
  `agni_os_platform`.
- **D3. Borne de vague.** Pas de sous-processus (P3), pas de
  métadonnées de fichier (taille/mtime), pas de récursion de
  répertoire, pas de `chdir`/cwd (les chemins restent relatifs
  au cwd du processus comme en C).

## Étapes

- [ ] Plan (ce commit).
- [x] Runtime C : les cinq helpers (getenv, opendir/readdir,
  lecture/écriture binaire par longueur, plateforme) ; includes
  `<sys/stat.h>`/`<dirent.h>`.
- [x] Typeur+codegen : builtins `os_env`, `os_read_dir`,
  `os_read_bytes`, `os_write_bytes`, `os_platform` (signatures,
  appels runtime, déclarations LLVM).
- [x] `std/os.ag` : extern libc + helpers runtime, wrappers
  `os_exists/is_dir/is_file/remove/mkdir` ; import dans `mula.ag`.
- [x] Fixture `run/os_module.ag` (environnement via une variable
  posée par le harnais ? non — écriture/lecture binaire avec NUL,
  mkdir/exists/is_dir/remove dans un sous-répertoire temporaire
  du cwd puis nettoyage, read_dir comptage+présence, plateforme
  non-vide) — le harnais e2e épingle le cwd de fixture.
- [x] Docs : § stdlib, TODO ligne 344 annotée volet fait,
  bilan.

## Bilan

> **Bilan module os (rempli en clôture, commit de base `de523be`).**
>
> - **Tests unitaires** : 309 inchangé ; suite e2e/cli/API verte. **Fixture ajoutée** : `run/os_module.ag` (nettoyage complet du répertoire temporaire vérifié).
> - **Livré** : env, plateforme, exists/is_dir/is_file/remove/mkdir, read_dir, E/S binaires sûrs aux NUL — builtins runtime pour les retours composites, extern libc pour le reste.
> - **Inattendus** : les noms `agni_*` sont refusés en `extern` (garde anti-usurpation P2A) — `os_is_dir/is_file` sont donc des builtins plutôt que des extern ; `os_read_dir` construit son tableau par `agni_array_push` runtime (recopie arène sur pile commune, correct hors marques de scope).
> - **Reste** : sous-processus (P3), métadonnées de fichiers, récursion de répertoires, `chdir`.

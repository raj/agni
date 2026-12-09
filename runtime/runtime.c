#ifndef _GNU_SOURCE
#define _GNU_SOURCE
#endif
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
#include <errno.h>
#include <sys/mman.h>
#include <sys/types.h>
#include <pthread.h>
#include <unistd.h>
#include <math.h>
#include <time.h>
#include <sys/time.h>
#include <sched.h>
#include <stdatomic.h>

// Pile de données de 64 Mo isolée par thread (style Goose Data Stack)
#define AGNI_STACK_DEFAULT_CAP (64 * 1024 * 1024)

static __thread char* agni_data_stack = NULL;
static __thread uint64_t agni_data_stack_top = 0;
static __thread uint64_t agni_data_stack_cap = 0;
// Origine de la pile de données : 1 = mmap, 0 = repli malloc (libération différente)
static __thread int agni_data_stack_is_mmap = 0;

// Pile fantôme des marques de scope (क्षेत्र) actives.
// Nécessaire au push dynamique (योजय) : une श्रेणी ne peut être étendue que si
// aucune marque de scope active ne risquerait de tronquer sa croissance au rollback.
// Chaque marque mémorise aussi le nombre de tâches (प्रतिज्ञा) lancées par le
// thread courant au moment de l'ouverture du क्षेत्र : le rollback joint les
// tâches lancées depuis (concurrence structurée).
#define AGNI_MAX_SCOPE_MARKS 1024
typedef struct {
    uint64_t top;     // sommet de la pile de données à l'ouverture du scope
    int64_t ntasks;   // nombre de tâches enregistrées à l'ouverture du scope
} agni_scope_mark_t;
static __thread agni_scope_mark_t agni_scope_marks[AGNI_MAX_SCOPE_MARKS];
static __thread int64_t agni_scope_depth = 0;

// Liste thread-locale des tâches lancées par le thread courant (définie plus bas)
static __thread int64_t agni_tasks_len = 0;
void agni_task_join_from(int64_t mark);

// Un seul thread exécute exit() : appeler exit() depuis plusieurs threads à la
// fois est un comportement indéfini.
static atomic_int agni_panicking = 0;

__attribute__((noreturn)) void agni_panic(const char* msg) {
    if (atomic_exchange(&agni_panicking, 1) != 0) {
        // Un autre thread est déjà en train de terminer le processus : attendre.
        for (;;) {
            pause();
        }
    }
    fprintf(stderr, "\n🔥 [अग्नि-प्रमाद / Agni Panic] : %s\n", msg ? msg : "(null)");
    exit(1);
}

// ---------------------------------------------------------------------------
// Arguments du programme : chemin de l'exécutable, puis ce qui suit '--'
// dans `agnic run prog.ag -- args`, ou les arguments du binaire lui-même.
// ---------------------------------------------------------------------------

static int agni_argc = 0;
static char** agni_argv = NULL;

void agni_set_args(int argc, char** argv) {
    agni_argc = argc;
    agni_argv = argv;
}


void agni_init(void) {
    if (agni_data_stack != NULL) {
        return;
    }
    agni_data_stack_cap = AGNI_STACK_DEFAULT_CAP;
    void* mem = mmap(
        NULL,
        agni_data_stack_cap,
        PROT_READ | PROT_WRITE,
        MAP_PRIVATE | MAP_ANONYMOUS,
        -1,
        0
    );
    if (mem == MAP_FAILED) {
        // Repli sur malloc en cas d'échec mmap
        mem = malloc(agni_data_stack_cap);
        if (!mem) {
            agni_data_stack_cap = 0;
            agni_panic("Impossible d'allouer la pile de données Agni (Data Stack)");
        }
        agni_data_stack_is_mmap = 0;
    } else {
        agni_data_stack_is_mmap = 1;
    }
    agni_data_stack = (char*)mem;
    agni_data_stack_top = 0;
}

// Libère la pile de données du thread courant selon son origine (mmap / malloc)
static void agni_stack_release(void) {
    if (agni_data_stack == NULL) {
        return;
    }
    if (agni_data_stack_is_mmap) {
        munmap(agni_data_stack, agni_data_stack_cap);
    } else {
        free(agni_data_stack);
    }
    agni_data_stack = NULL;
    agni_data_stack_top = 0;
    agni_data_stack_cap = 0;
    agni_data_stack_is_mmap = 0;
    agni_scope_depth = 0;
}

uint64_t agni_stack_save(void) {
    if (agni_data_stack == NULL) {
        agni_init();
    }
    if (agni_scope_depth >= AGNI_MAX_SCOPE_MARKS) {
        // Ignorer la marque fausserait योजय (push) et la jointure des tâches
        agni_panic("Trop de क्षेत्र (scopes) imbriqués : limite de 1024 niveaux dépassée");
    }
    agni_scope_marks[agni_scope_depth].top = agni_data_stack_top;
    agni_scope_marks[agni_scope_depth].ntasks = agni_tasks_len;
    agni_scope_depth++;
    return agni_data_stack_top;
}

// Retire les marques d'indice >= depth en joignant d'abord les tâches lancées
// depuis la plus ancienne d'entre elles.
static void agni_pop_marks_to(int64_t depth) {
    if (depth < agni_scope_depth) {
        agni_task_join_from(agni_scope_marks[depth].ntasks);
        agni_scope_depth = depth;
    }
}

void agni_stack_restore(uint64_t mark) {
    if (mark > agni_data_stack_cap) {
        agni_panic("Marque de pile de données invalide (stack_restore)");
    }
    // Dépile les marques des scopes désormais terminés : toutes celles situées
    // au-dessus de la marque, puis UNE SEULE marque égale (celle du scope qui
    // se ferme). Deux क्षेत्र imbriqués sans allocation entre eux ont la même
    // marque : fermer l'intérieur ne doit pas fermer l'extérieur.
    int64_t depth = agni_scope_depth;
    while (depth > 0 && agni_scope_marks[depth - 1].top > mark) {
        depth--;
    }
    if (depth > 0 && agni_scope_marks[depth - 1].top == mark) {
        depth--;
    }
    // Jointure des tâches AVANT de libérer la mémoire qu'elles pourraient lire
    agni_pop_marks_to(depth);
    agni_data_stack_top = mark;
}

void* agni_stack_alloc(uint64_t bytes) {
    if (agni_data_stack == NULL) {
        agni_init();
    }
    // Le pointeur retourné est aligné sur 8 octets (en-têtes i64, agrégats) :
    // on comble par du padding si le sommet est désaligné (ex. après une
    // श्रेणी d'éléments étroits). L'avancement est ensuite EXACTEMENT de
    // `bytes` octets : une श्रेणी de 1000 u8 occupe 1008 octets, pas 1016,
    // et l'extension en place de agni_array_push reste possible.
    uint64_t padding = (8 - (agni_data_stack_top & 7)) & 7;
    uint64_t start = agni_data_stack_top + padding;
    // Test sans débordement : on compare à l'espace restant (top <= cap)
    if (start > agni_data_stack_cap || bytes > agni_data_stack_cap - start) {
        agni_panic("Dépassement de capacité de la pile de données (Data Stack Overflow)");
    }
    void* ptr = (void*)(agni_data_stack + start);
    agni_data_stack_top = start + bytes;
    return ptr;
}

uint64_t agni_stack_used(void) {
    return agni_data_stack_top;
}

// Profondeur courante de la pile fantôme de marques (pour la promotion au retour)
int64_t agni_mark_depth(void) {
    return agni_scope_depth;
}

void agni_truncate_marks(int64_t depth) {
    if (depth >= 0 && depth <= agni_scope_depth) {
        agni_pop_marks_to(depth);
    }
}

void agni_bounds_check(int64_t index, int64_t len) {
    if (index < 0 || index >= len) {
        char err[128];
        snprintf(err, sizeof(err), "Index hors limites : index %lld pour une taille de %lld", (long long)index, (long long)len);
        agni_panic(err);
    }
}

// Concaténation dynamique de chaînes sur la pile de données
char* agni_string_concat(const char* s1, const char* s2) {
    if (!s1) s1 = "";
    if (!s2) s2 = "";
    size_t l1 = strlen(s1);
    size_t l2 = strlen(s2);
    char* res = (char*)agni_stack_alloc(l1 + l2 + 1);
    memcpy(res, s1, l1);
    memcpy(res + l1, s2, l2);
    res[l1 + l2] = '\0';
    return res;
}

int64_t agni_vakya_dairghyam(const char* s) {
    if (!s) return 0;
    return (int64_t)strlen(s);
}

int64_t agni_vakya_antarbhavati(const char* haystack, const char* needle) {
    if (!haystack || !needle) return 0;
    return (strstr(haystack, needle) != NULL) ? 1 : 0;
}

int64_t agni_vakya_tulana(const char* s1, const char* s2) {
    if (!s1 && !s2) return 0;
    if (!s1) return -1;
    if (!s2) return 1;
    return (int64_t)strcmp(s1, s2);
}

char* agni_vakya_sankhya(int64_t n) {
    char buf[64];
    int len = snprintf(buf, sizeof(buf), "%lld", (long long)n);
    char* res = (char*)agni_stack_alloc(len + 1);
    memcpy(res, buf, len + 1);
    return res;
}

// =========================================================================
// Parsing chaîne -> nombre (अङ्क_पठ / दशांश_पठ)
// Sémantique stricte : espaces de début/fin ignorés, la CHAÎNE ENTIÈRE doit
// être le nombre (sinon panic explicite, cohérent avec bounds-check/overflow).
// =========================================================================

static void agni_skip_ws(const char** p) {
    while (**p == ' ' || **p == '\t' || **p == '\n' || **p == '\r') {
        (*p)++;
    }
}

// Convertit les chiffres devanāgarī (०..९, U+0966..U+096F) d'une chaîne en
// chiffres ASCII pour strtoll/strtod. Retourne la chaîne inchangée (zéro copie)
// s'il n'y a rien à convertir ; sinon alloue la copie convertie sur la pile de
// données (recyclée au rollback du क्षेत्र courant).
static const char* agni_normalize_devanagari_digits(const char* s) {
    const unsigned char* p = (const unsigned char*)s;
    int has_devanagari = 0;
    for (; *p; p++) {
        if (p[0] == 0xE0 && p[1] == 0xA5 && p[2] >= 0xA6 && p[2] <= 0xAF) {
            has_devanagari = 1;
            break;
        }
    }
    if (!has_devanagari) {
        return s;
    }
    size_t len = strlen(s);
    char* res = (char*)agni_stack_alloc(len + 1);
    const unsigned char* src = (const unsigned char*)s;
    char* dst = res;
    while (*src) {
        if (src[0] == 0xE0 && src[1] == 0xA5 && src[2] >= 0xA6 && src[2] <= 0xAF) {
            *dst++ = (char)('0' + (src[2] - 0xA6));
            src += 3;
        } else {
            *dst++ = (char)*src++;
        }
    }
    *dst = '\0';
    return res;
}

// Message de panic tronquant proprement la chaîne fautive
static void agni_panic_unparsable(const char* op, const char* type_str, const char* s) {
    char msg[192];
    snprintf(msg, sizeof(msg),
             "%s : impossible de lire un %s dans '%.32s'",
             op, type_str, (s == NULL) ? "" : s);
    agni_panic(msg);
}

int64_t agni_anka_patha(const char* s) {
    if (!s) {
        agni_panic("अङ्क_पठ (anka_patha / parse_int) : chaîne nulle (Null pointer)");
    }
    const char* norm = agni_normalize_devanagari_digits(s);
    const char* p = norm;
    agni_skip_ws(&p);
    char* end = NULL;
    errno = 0;
    long long v = strtoll(p, &end, 10);
    if (end == p) {
        agni_panic_unparsable("अङ्क_पठ (anka_patha / parse_int)", "पूर्णाङ्कः (entier)", s);
    }
    agni_skip_ws((const char**)&end);
    if (*end != '\0') {
        agni_panic_unparsable("अङ्क_पठ (anka_patha / parse_int)", "पूर्णाङ्कः (entier)", s);
    }
    if (errno == ERANGE) {
        char msg[160];
        snprintf(msg, sizeof(msg),
                 "अङ्क_पठ (parse_int) : '%.32s' dépasse les limites du पूर्णाङ्कः (i64)", s);
        agni_panic(msg);
    }
    return (int64_t)v;
}

double agni_dashamsha_patha(const char* s) {
    if (!s) {
        agni_panic("दशांश_पठ (dashamsha_patha / parse_float) : chaîne nulle (Null pointer)");
    }
    const char* norm = agni_normalize_devanagari_digits(s);
    const char* p = norm;
    agni_skip_ws(&p);
    char* end = NULL;
    errno = 0;
    double v = strtod(p, &end);
    if (end == p) {
        agni_panic_unparsable("दशांश_पठ (dashamsha_patha / parse_float)", "दशांशः (flottant)", s);
    }
    agni_skip_ws((const char**)&end);
    if (*end != '\0') {
        agni_panic_unparsable("दशांश_पठ (dashamsha_patha / parse_float)", "दशांशः (flottant)", s);
    }
    if (errno == ERANGE && isinf(v)) {
        // Les littéraux 'inf'/'nan' restent acceptés (pas d'ERANGE) ;
        // seul le débordement réel (ERANGE -> ±inf) panique.
        char msg[160];
        snprintf(msg, sizeof(msg),
                 "दशांश_पठ (parse_float) : '%.32s' dépasse les limites du दशांशः (f64)", s);
        agni_panic(msg);
    }
    return v;
}

// Alloue un tableau d'éléments de taille elem_size sur la pile de données.
// Structure mémoire plate : [taille (8 octets)] [élément 0] [élément 1] ...
int64_t* agni_array_new(int64_t len, uint64_t elem_size) {
    if (len < 0) {
        agni_panic("Taille de tableau négative interdite");
    }
    if (elem_size == 0) {
        agni_panic("Taille d'élément nulle interdite");
    }
    // (len * elem_size + 8) ne doit pas déborder
    if ((uint64_t)len > (UINT64_MAX - 8) / elem_size) {
        agni_panic("Taille de tableau trop grande (débordement de la taille en octets)");
    }
    uint64_t bytes = 8 + (uint64_t)len * elem_size;
    int64_t* arr = (int64_t*)agni_stack_alloc(bytes);
    arr[0] = len;
    memset(arr + 1, 0, (size_t)len * elem_size);
    return arr;
}

// Tableau de chaînes (créneaux i64) : [0] est le chemin du programme.
int64_t* agni_args(void) {
    agni_init();
    int64_t n = (agni_argc > 0) ? (int64_t)agni_argc : 0;
    int64_t* arr = agni_array_new(n, sizeof(int64_t));
    for (int64_t i = 0; i < n; i++) {
        arr[1 + i] = (int64_t)(intptr_t)agni_argv[i];
    }
    return arr;
}

int64_t agni_array_len(int64_t* arr) {
    if (!arr) return 0;
    return arr[0];
}

// Ajoute dynamiquement un élément non initialisé à la fin d'une श्रेणी.
// Le codegen écrit ensuite la valeur avec son type et son alignement réels.
// Stratégie d'arène :
//   - si le tableau est au sommet de la pile de données et qu'aucun scope (क्षेत्र)
//     actif ne tronquerait sa croissance : extension en place par pointer bump (O(1)) ;
//   - sinon : recopie dans un tableau plus grand (l'ancien sera recyclé au rollback) ;
//   - si le tableau précède une marque de scope active : panique explicite, car
//     l'extension serait libérée par le rollback du क्षेत्र tandis que la variable survit.
int64_t* agni_array_push(int64_t* arr, uint64_t elem_size) {
    if (!arr) {
        agni_panic("Tentative d'ajout (योजय / push) dans un tableau nul (Null pointer)");
    }
    if (elem_size == 0) {
        agni_panic("Taille d'élément nulle interdite");
    }
    int64_t len = arr[0];
    if (len < 0 || len == INT64_MAX
        || (uint64_t)(len + 1) > (UINT64_MAX - 8) / elem_size) {
        agni_panic("योजय (push) : taille de श्रेणी invalide");
    }
    uint64_t arr_bytes = 8 + (uint64_t)len * elem_size;
    char* arr_start = (char*)arr;

    if (agni_data_stack != NULL
        && arr_start >= agni_data_stack
        && arr_start < agni_data_stack + agni_data_stack_cap) {
        uint64_t arr_end_off = (uint64_t)(arr_start - agni_data_stack) + arr_bytes;
        // Marque de scope la plus profonde encore active
        uint64_t floor_off = (agni_scope_depth > 0)
            ? agni_scope_marks[agni_scope_depth - 1].top
            : 0;
        if (floor_off >= arr_end_off) {
            agni_panic("योजय (push) interdit : la श्रेणी précède le क्षेत्र (scope) actif ; "
                       "déclarez le tableau à l'intérieur du क्षेत्र pour pouvoir l'étendre");
        }
        if (arr_end_off == agni_data_stack_top) {
            // Extension en place : avancement exact de elem_size octets,
            // sans padding d'alignement (le prochain agni_stack_alloc
            // comblera si nécessaire).
            if (elem_size > agni_data_stack_cap - agni_data_stack_top) {
                agni_panic("Dépassement de capacité de la pile de données (Data Stack Overflow)");
            }
            agni_data_stack_top += elem_size;
            arr[0] = len + 1;
            return arr;
        }
    }

    // Repli : recopie complète sur la pile de données (sémantique d'arène, zéro free)
    int64_t* res = agni_array_new(len + 1, elem_size);
    memcpy(res + 1, arr + 1, (size_t)len * elem_size);
    return res;
}

// =========================================================================
// Promotion au retour (प्रतिगच्छ) : copie automatique vers la pile appelante
//
// Quand une fonction retourne une श्रेणी ou un वाक्यम् alors que des क्षेत्र
// y sont encore actifs, le rollback de ces blocs (exécuté avant le ret)
// libérerait la valeur retournée -> pointeur pendant. La promotion :
//   1. copie la valeur dans une zone temporaire au sommet courant ;
//   2. ramène le pointeur de pile au niveau d'ENTRÉE de la fonction
//      (en tronquant précisément les marques de scopes de la fonction,
//      sans toucher à celles de l'appelant) ;
//   3. réalloue à ce niveau et recopie : la valeur survit alors à tous les
//      rollbacks de la fonction ET à ceux de l'appelant.
// Si la valeur vit déjà sous le niveau d'entrée (ex. paramètre transmis tel
// quel), aucune copie n'est faite, mais le rollback au niveau d'entrée a
// quand même lieu (le codegen n'émet pas de restaurations sur ce chemin).
//
// La copie se fait directement par memmove : la source (au-dessus du niveau
// d'entrée, ou hors Data Stack comme un littéral global) peut chevaucher la
// destination (au niveau d'entrée), memmove gère ce recouvrement.
// Les tâches lancées dans les scopes retirés sont jointes AVANT toute
// écriture (elles peuvent lire la zone écrasée).
// =========================================================================
static void* agni_promote_bytes(const void* val, uint64_t bytes, uint64_t entry_top, int64_t marks0) {
    if (agni_data_stack == NULL) {
        agni_init();
    }
    if (entry_top > agni_data_stack_top) {
        agni_panic("Promotion au retour : niveau d'entrée de pile invalide");
    }
    const char* v = (const char*)val;
    agni_truncate_marks(marks0);                      // retire les marques de la fonction (+ jointure)
    // Déjà sous le niveau d'entrée de la fonction : pas de copie
    if (v >= agni_data_stack && v < agni_data_stack + entry_top) {
        agni_data_stack_top = entry_top;
        return (void*)val;
    }
    agni_data_stack_top = entry_top;                  // rollback au niveau d'entrée
    char* res = (char*)agni_stack_alloc(bytes);       // réallocation au niveau appelant
    memmove(res, val, bytes);                         // recouvrement possible
    return res;
}

int64_t* agni_array_promote(int64_t* arr, uint64_t elem_size, uint64_t entry_top, int64_t marks0) {
    if (!arr) {
        agni_panic("Promotion d'une श्रेणी nulle au retour (Null pointer)");
    }
    if (elem_size == 0 || arr[0] < 0
        || (uint64_t)arr[0] > (UINT64_MAX - 8) / elem_size) {
        agni_panic("Promotion d'une श्रेणी de taille invalide");
    }
    uint64_t bytes = 8 + (uint64_t)arr[0] * elem_size;
    return (int64_t*)agni_promote_bytes(arr, bytes, entry_top, marks0);
}

char* agni_vakya_promote(char* s, uint64_t entry_top, int64_t marks0) {
    if (!s) {
        agni_panic("Promotion d'un वाक्यम् nul au retour (Null pointer)");
    }
    uint64_t bytes = (uint64_t)strlen(s) + 1;
    return (char*)agni_promote_bytes(s, bytes, entry_top, marks0);
}

// =========================================================================
// Concurrence Structurée (Phase 4 - Tâches, Coroutines & Canaux नाडी)
//
// Chaque thread tient la liste des tâches (प्रतिज्ञा) qu'il a lancées.
// Seul ce thread propriétaire joint ses tâches (pratikshasva, rollback de
// क्षेत्र, agni_task_join_from), donc l'état « joint » n'est lu et écrit que
// par lui : pas de course de données, et jamais deux pthread_join sur le
// même thread. Le résultat est écrit par le worker avant sa terminaison et
// lu par le propriétaire après pthread_join (relation happens-before).
// =========================================================================

typedef struct {
    pthread_t thread;
    pthread_t owner;          // thread qui a lancé la tâche (seul autorisé à joindre)
    void* (*fn)(void*);
    void* arg;
    int64_t result;           // i64 renvoyé par la fonction de tâche
    int joined;               // lu/écrit uniquement par le thread propriétaire
} agni_task_t;

static __thread agni_task_t** agni_tasks = NULL;
static __thread int64_t agni_tasks_cap = 0;
// (agni_tasks_len est déclaré en tête de fichier : utilisé par agni_stack_save)

void* agni_env_alloc(uint64_t bytes) {
    if (bytes == 0) bytes = 8;
    void* ptr = malloc(bytes);
    if (!ptr) agni_panic("Échec d'allocation d'environnement asynchrone");
    return ptr;
}

void agni_env_free(void* ptr) {
    if (ptr) free(ptr);
}

// Joint la tâche si ce n'est pas déjà fait (idempotent, thread propriétaire)
static void agni_task_join_once(agni_task_t* t) {
    if (t->joined) {
        return;
    }
    int rc = pthread_join(t->thread, NULL);
    if (rc != 0) {
        agni_panic("Impossible de joindre le thread de la tâche (pthread_join)");
    }
    t->joined = 1;
}

static void* agni_task_worker(void* raw_task) {
    agni_task_t* t = (agni_task_t*)raw_task;
    void* res = t->fn(t->arg);
    t->result = (int64_t)(intptr_t)res;
    // Concurrence structurée : les sous-tâches lancées par cette tâche sont
    // jointes avant de libérer la pile de données qu'elles peuvent lire.
    agni_task_join_from(0);
    free(agni_tasks);
    agni_tasks = NULL;
    agni_tasks_cap = 0;
    agni_tasks_len = 0;
    // Nettoyage de la pile de données thread-locale (mmap ou malloc)
    agni_stack_release();
    return NULL;
}

agni_task_t* agni_task_spawn(void* (*fn)(void*), void* arg) {
    if (!fn) agni_panic("Lancement d'une tâche sans fonction (Null pointer)");
    // Réserver la place dans la liste AVANT de créer le thread
    if (agni_tasks_len == agni_tasks_cap) {
        int64_t new_cap = (agni_tasks_cap == 0) ? 8 : agni_tasks_cap * 2;
        agni_task_t** grown = (agni_task_t**)realloc(agni_tasks, (size_t)new_cap * sizeof(agni_task_t*));
        if (!grown) agni_panic("Échec d'allocation de la liste des tâches");
        agni_tasks = grown;
        agni_tasks_cap = new_cap;
    }
    agni_task_t* t = (agni_task_t*)malloc(sizeof(agni_task_t));
    if (!t) agni_panic("Échec d'allocation de coroutine / tâche");
    t->owner = pthread_self();
    t->fn = fn;
    t->arg = arg;
    t->result = 0;
    t->joined = 0;
    if (pthread_create(&t->thread, NULL, agni_task_worker, t) != 0) {
        free(t);
        agni_panic("Impossible de créer le thread de la coroutine");
    }
    agni_tasks[agni_tasks_len++] = t;
    return t;
}

// प्रतीक्षस्व (pratikshasva / await) : joint si nécessaire et renvoie le
// résultat. Ne libère PAS la tâche (libérée par agni_task_join_from) : un
// deuxième await renvoie le même résultat.
int64_t agni_task_await(agni_task_t* task) {
    if (!task) {
        agni_panic("प्रतीक्षस्व (await) sur une tâche nulle (Null pointer)");
    }
    if (!pthread_equal(task->owner, pthread_self())) {
        agni_panic("प्रतीक्षस्व (await) depuis un thread qui n'a pas lancé la tâche");
    }
    agni_task_join_once(task);
    return task->result;
}

// Nombre de tâches enregistrées par le thread courant
int64_t agni_task_mark(void) {
    return agni_tasks_len;
}

// Joint toutes les tâches d'indice >= mark, les libère et tronque la liste.
// Sans effet si mark >= nombre de tâches courant.
void agni_task_join_from(int64_t mark) {
    if (mark < 0) {
        agni_panic("Marque de tâches invalide (join_from)");
    }
    if (mark >= agni_tasks_len) {
        return;
    }
    for (int64_t i = mark; i < agni_tasks_len; i++) {
        agni_task_join_once(agni_tasks[i]);
    }
    for (int64_t i = mark; i < agni_tasks_len; i++) {
        free(agni_tasks[i]);
        agni_tasks[i] = NULL;
    }
    agni_tasks_len = mark;
}

typedef struct {
    int64_t* buffer;
    int64_t capacity;
    int64_t head;
    int64_t tail;
    int64_t count;
    int closed;
    pthread_mutex_t mutex;
    pthread_cond_t not_empty;
    pthread_cond_t not_full;
} agni_nadi_t;

agni_nadi_t* agni_nadi_new(int64_t cap) {
    if (cap <= 0) cap = 1;
    if ((uint64_t)cap > SIZE_MAX / sizeof(int64_t)) {
        agni_panic("Capacité de canal (नाडी) trop grande");
    }
    agni_nadi_t* ch = (agni_nadi_t*)malloc(sizeof(agni_nadi_t));
    if (!ch) agni_panic("Échec d'allocation du canal (नाडी)");
    ch->buffer = (int64_t*)malloc(sizeof(int64_t) * (size_t)cap);
    if (!ch->buffer) {
        free(ch);
        agni_panic("Échec d'allocation du tampon du canal (नाडी)");
    }
    ch->capacity = cap;
    ch->head = 0;
    ch->tail = 0;
    ch->count = 0;
    ch->closed = 0;
    if (pthread_mutex_init(&ch->mutex, NULL) != 0
        || pthread_cond_init(&ch->not_empty, NULL) != 0
        || pthread_cond_init(&ch->not_full, NULL) != 0) {
        agni_panic("Échec d'initialisation des primitives de synchronisation du canal (नाडी)");
    }
    return ch;
}

void agni_nadi_send(agni_nadi_t* ch, int64_t val) {
    if (!ch) {
        agni_panic("प्रेषय (preshaya / send) sur un canal (नाडी) nul (Null pointer)");
    }
    pthread_mutex_lock(&ch->mutex);
    while (ch->count == ch->capacity && !ch->closed) {
        pthread_cond_wait(&ch->not_full, &ch->mutex);
    }
    if (ch->closed) {
        pthread_mutex_unlock(&ch->mutex);
        agni_panic("Envoi sur un canal fermé");
    }
    ch->buffer[ch->tail] = val;
    ch->tail = (ch->tail + 1) % ch->capacity;
    ch->count++;
    pthread_cond_signal(&ch->not_empty);
    pthread_mutex_unlock(&ch->mutex);
}

int64_t agni_nadi_recv(agni_nadi_t* ch) {
    if (!ch) {
        agni_panic("स्वीकुरु (svikuru / recv) sur un canal (नाडी) nul (Null pointer)");
    }
    pthread_mutex_lock(&ch->mutex);
    while (ch->count == 0 && !ch->closed) {
        pthread_cond_wait(&ch->not_empty, &ch->mutex);
    }
    if (ch->count == 0 && ch->closed) {
        pthread_mutex_unlock(&ch->mutex);
        return 0;
    }
    int64_t val = ch->buffer[ch->head];
    ch->head = (ch->head + 1) % ch->capacity;
    ch->count--;
    pthread_cond_signal(&ch->not_full);
    pthread_mutex_unlock(&ch->mutex);
    return val;
}

// =========================================================================
// Bibliothèque Standard Mūla / मूल (Phase 6 - Math, Système, Fichiers, I/O)
// =========================================================================

double agni_vargamulam(double x) {
    return sqrt(x);
}

double agni_ghatam(double b, double e) {
    return pow(b, e);
}

int64_t agni_paramamulyam(int64_t x) {
    if (x == INT64_MIN) {
        // |INT64_MIN| n'est pas représentable (llabs serait un UB)
        agni_panic("परममूल्यम् (paramamulyam / abs) : débordement, |INT64_MIN| n'est pas un पूर्णाङ्कः (i64)");
    }
    return (x < 0) ? -x : x;
}

void agni_virama(int64_t ms) {
    if (ms <= 0) return;
    // nanosleep (pas usleep : ms * 1000 déborde et usleep est limité à 1 s
    // par POSIX) ; reprise du temps restant après interruption par un signal.
    struct timespec req;
    req.tv_sec = (time_t)(ms / 1000);
    req.tv_nsec = (long)((ms % 1000) * 1000000);
    struct timespec rem;
    while (nanosleep(&req, &rem) != 0) {
        if (errno != EINTR) {
            break;
        }
        req = rem;
    }
}

void agni_samarpana(void) {
    sched_yield();
}

int64_t agni_samaya_mili(void) {
    struct timeval tv;
    gettimeofday(&tv, NULL);
    return (int64_t)tv.tv_sec * 1000 + (int64_t)tv.tv_usec / 1000;
}

char* agni_sanchika_patha(const char* path) {
    if (!path) return "";
    FILE* f = fopen(path, "rb");
    if (!f) return "";
    if (fseek(f, 0, SEEK_END) != 0) {
        fclose(f);
        return "";
    }
    long sz = ftell(f);
    if (sz < 0) {
        fclose(f);
        return "";
    }
    if (fseek(f, 0, SEEK_SET) != 0) {
        fclose(f);
        return "";
    }
    // Si la taille dépasse la pile de données, agni_stack_alloc panique
    char* buf = (char*)agni_stack_alloc((uint64_t)sz + 1);
    size_t read_bytes = fread(buf, 1, (size_t)sz, f);
    buf[read_bytes] = '\0';
    fclose(f);
    return buf;
}

int64_t agni_sanchika_likha(const char* path, const char* content) {
    if (!path || !content) return 0;
    FILE* f = fopen(path, "wb");
    if (!f) return 0;
    size_t len = strlen(content);
    size_t written = fwrite(content, 1, len, f);
    fclose(f);
    return (written == len) ? 1 : 0;
}

// पठ_पङ्क्ति (patha_pankti / read_line) : lit une ligne ENTIÈRE de stdin
// (sans limite de longueur), sans le '\n' / '\r\n' final. Chaîne vide en fin
// de fichier. Le résultat est copié sur la pile de données et le tampon de
// getline est libéré.
char* agni_patha_pankti(void) {
    char* line = NULL;
    size_t line_cap = 0;
    errno = 0;
    ssize_t n = getline(&line, &line_cap, stdin);
    if (n < 0) {
        int err = errno;
        free(line);
        if (err == ENOMEM) {
            agni_panic("पठ_पङ्क्ति (patha_pankti) : mémoire insuffisante pour lire la ligne");
        }
        return "";
    }
    size_t len = (size_t)n;
    if (len > 0 && line[len - 1] == '\n') {
        len--;
    }
    if (len > 0 && line[len - 1] == '\r') {
        len--;
    }
    line[len] = '\0';
    char* buf = (char*)agni_stack_alloc((uint64_t)len + 1);
    memcpy(buf, line, len + 1);
    free(line);
    return buf;
}

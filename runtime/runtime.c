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
#include <sys/stat.h>
#include <dirent.h>
#include <pthread.h>
#include <unistd.h>
#include <fcntl.h>
#include <math.h>
#include <time.h>
#include <sys/time.h>
#include <sys/wait.h>
#include <sched.h>
#include <signal.h>
#include <sys/resource.h>
#include <stdatomic.h>
#include <stdarg.h>
#if defined(__linux__) || defined(__APPLE__)
#include <execinfo.h>
#endif

// Piles de données par thread (style Goose Data Stack), étape 8 : N piles.
// La pile 0 est la pile commune historique (chaînes, littéraux, promotions) ;
// chaque pile id > 0 appartient à une variable locale `T[>..]` du codegen.
// Chaque pile réserve 1 Gio d'espace d'adressage virtuel (mmap anonyme,
// pages à la demande) suivis d'une page de garde PROT_NONE : un dépassement
// par écriture directe avorte proprement (voir le handler SIGSEGV).
#define AGNI_STACK_DEFAULT_CAP (1024ULL * 1024 * 1024)
#define AGNI_STACK_COMMON_ID 0

// Pile fantôme des marques de scope (क्षेत्र) actives d'une pile.
// Nécessaire au push dynamique (योजय) : une श्रेणी ne peut être étendue que si
// aucune marque de scope active ne risquerait de tronquer sa croissance au rollback.
// Chaque marque mémorise aussi le nombre de tâches (प्रतिज्ञा) lancées par le
// thread courant au moment de l'ouverture du क्षेत्र : le rollback joint les
// tâches lancées depuis (concurrence structurée, pile commune uniquement).
#define AGNI_MAX_SCOPE_MARKS 1024
typedef struct {
    uint64_t top;     // sommet de la pile à l'ouverture du scope
    int64_t ntasks;   // nombre de tâches enregistrées à l'ouverture du scope
} agni_scope_mark_t;

typedef struct {
    char* base;             // début de la zone utile (cap octets)
    uint64_t cap;           // capacité utile
    uint64_t top;           // sommet courant (offset depuis base)
    uint64_t map_len;       // longueur mmap totale (cap + garde)
    uint64_t guard_len;     // taille de la page de garde
    agni_scope_mark_t marks[AGNI_MAX_SCOPE_MARKS];
    int64_t scope_depth;
} AgniStack;

static void agni_stack_release(void);
static void agni_stacks_cleanup(void* unused);
static void agni_stacks_cleanup_init(void);
static pthread_key_t agni_stacks_cleanup_key;
static pthread_once_t agni_stacks_cleanup_once = PTHREAD_ONCE_INIT;

static __thread AgniStack* agni_stacks = NULL;      // piles du thread, par identifiant
static __thread uint64_t agni_stacks_count = 0;      // nombre de piles créées
static __thread uint64_t agni_stacks_map_len = 0;    // octets mappés du tableau

static AgniStack* agni_stack_get(int64_t id);        // définition plus bas
static void agni_stack_init_one(AgniStack* st);

// Liste thread-locale des tâches lancées par le thread courant (définie plus bas)
static __thread int64_t agni_tasks_len = 0;
void agni_task_join_from(int64_t mark);

// Un seul thread exécute exit() : appeler exit() depuis plusieurs threads à la
// fois est un comportement indéfini.
static atomic_int agni_panicking = 0;

/* Pile fantôme d'appels (traces par cadre) : un cadre par fonction Agni,
 * poussé à l'entrée, dépilé à chaque retour ; `loc` est la dernière
 * position d'instruction marquée dans le cadre ("fichier:ligne:col").
 * N'émet des marqueurs que le code compilé en mode debug (`--debug` ou
 * -O 0) : en mode optimisé, un appel externe par instruction coûterait
 * 1,4× à 2,9× sur les benchmarks. */
#define AGNI_MAX_FRAMES 1024
typedef struct { const char* fn; const char* loc; } AgniFrame;
static __thread AgniFrame agni_frames[AGNI_MAX_FRAMES];
/* Profondeur réelle : compte aussi les cadres trop profonds pour être
 * mémorisés, afin que chaque pop reste apparié à son push (sinon les pop
 * surnuméraires vidaient la pile des cadres encore vivants). */
static __thread int64_t agni_frame_depth = 0;
static __thread const char* agni_cur_loc = NULL;

void agni_frame_push(const char* fn) {
    if (agni_frame_depth < AGNI_MAX_FRAMES) {
        agni_frames[agni_frame_depth].fn = fn;
        agni_frames[agni_frame_depth].loc = NULL;
    }
    agni_frame_depth++;
}

void agni_frame_pop(void) {
    if (agni_frame_depth > 0) agni_frame_depth--;
}

void agni_set_loc(const char* loc) {
    if (agni_frame_depth > 0 && agni_frame_depth <= AGNI_MAX_FRAMES) {
        agni_frames[agni_frame_depth - 1].loc = loc;
    } else if (agni_frame_depth == 0) {
        agni_cur_loc = loc;
    }
}

/* Écrit tout `s` (longueur `n`) sur stderr, en reprenant après EINTR et
 * sur les écritures partielles. */
static void agni_write_all(const char* s, size_t n) {
    while (n > 0) {
        ssize_t w = write(STDERR_FILENO, s, n);
        if (w < 0) {
            if (errno == EINTR) continue;
            return;
        }
        s += w;
        n -= (size_t)w;
    }
}

__attribute__((noreturn)) void agni_panic(const char* msg) {
    if (atomic_exchange(&agni_panicking, 1) != 0) {
        // Un autre thread termine le processus : l'attendre, au plus ~10 s —
        // si lui-même s'était bloqué (écriture sur un tube plein), le
        // processus finit quand même au lieu de rester là.
        struct timespec pause10ms;
        pause10ms.tv_sec = 0;
        pause10ms.tv_nsec = 10 * 1000 * 1000L;
        for (int i = 0; i < 1000; i++) {
            (void)nanosleep(&pause10ms, NULL);
        }
        _exit(1);
    }
    // Message et trace par `write(2)` sur un tampon local, jamais par
    // `fprintf` : un autre thread arrêté au milieu d'une écriture stdio en
    // tiendrait le verrou, et le message de panique se bloquerait à son
    // tour. `_exit` saute les handlers de sortie et les vidages de flux
    // (le compilateur vide stdout après chaque मुद्रय).
    char buf[4096];
    int len = snprintf(buf, sizeof(buf),
                       "\n🔥 [अग्नि-प्रमाद / Agni Panic] : %s\n", msg ? msg : "(null)");
    if (len > 0) {
        agni_write_all(buf, (size_t)len < sizeof(buf) ? (size_t)len : sizeof(buf) - 1);
    }
    if (agni_frame_depth > 0) {
        /* Seuls les AGNI_MAX_FRAMES cadres les plus externes sont mémorisés. */
        int64_t shown = agni_frame_depth < AGNI_MAX_FRAMES ? agni_frame_depth : AGNI_MAX_FRAMES;
        len = snprintf(buf, sizeof(buf), "  Trace Agni (%lld cadre(s)%s) :\n",
                       (long long)agni_frame_depth,
                       agni_frame_depth > AGNI_MAX_FRAMES
                           ? ", les cadres plus profonds n'ont pas été mémorisés"
                           : "");
        if (len > 0) {
            agni_write_all(buf, (size_t)len < sizeof(buf) ? (size_t)len : sizeof(buf) - 1);
        }
        for (int64_t i = 0; i < shown; i++) {
            const AgniFrame* f = &agni_frames[shown - 1 - i];
            len = snprintf(buf, sizeof(buf), "    #%lld %s (%s)\n", (long long)i,
                           f->fn ? f->fn : "?", f->loc ? f->loc : "position inconnue");
            if (len > 0) {
                agni_write_all(buf, (size_t)len < sizeof(buf) ? (size_t)len : sizeof(buf) - 1);
            }
        }
    } else if (agni_cur_loc) {
        len = snprintf(buf, sizeof(buf), "  (%s)\n", agni_cur_loc);
        if (len > 0) {
            agni_write_all(buf, (size_t)len < sizeof(buf) ? (size_t)len : sizeof(buf) - 1);
        }
    }
#if defined(__linux__) || defined(__APPLE__)
    {
        // Stack trace (noms de fonctions si le binaire est lié avec -rdynamic).
        void* frames[32];
        int nframes = backtrace(frames, 32);
        if (nframes > 0) {
            static const char header[] = "Stack trace (Agni) :\n";
            agni_write_all(header, sizeof(header) - 1);
            backtrace_symbols_fd(frames, nframes, STDERR_FILENO);
        }
    }
#endif
    _exit(1);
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


// Page de garde : une écriture directe au-delà de la capacité d'une pile
// (ex. élément écrit par le codegen après allocation) faute dans la page
// PROT_NONE qui suit la zone utile. Le handler avorte proprement si l'adresse
// fautive tombe dans la garde d'une pile du thread courant ; sinon, panne
// mémoire ordinaire (comportement par défaut du processus).
static void* agni_mmap_zero(uint64_t bytes, const char* what);
static void agni_mmap_release(void* ptr, uint64_t bytes);

static atomic_int agni_guard_handler_installed = 0;

// Borne basse de la pile d'appels native du thread courant (voir
// agni_prepare_overflow_detection).
static __thread uintptr_t agni_native_lo = 0;
static __thread uintptr_t agni_native_min = 0;
static __thread int agni_native_known = 0;
// Fenêtre, au-dessus du bas de la pile, où une faute est un débordement.
#define AGNI_STACK_OVERFLOW_WINDOW (256u * 1024u)

static void agni_guardsegv_handler(int sig, siginfo_t* info, void* ctx) {
    (void)ctx;
    char* addr = (char*)info->si_addr;
    for (uint64_t i = 0; i < agni_stacks_count; i++) {
        AgniStack* st = &agni_stacks[i];
        if (st->base != NULL && st->guard_len > 0
            && addr >= st->base + st->cap
            && addr < st->base + st->cap + st->guard_len) {
            static const char msg[] =
                "\n🔥 [अग्नि-प्रमाद / Agni Panic] : Dépassement de la pile de données (page de garde)\n";
            ssize_t ignored = write(STDERR_FILENO, msg, sizeof(msg) - 1);
            (void)ignored;
            _exit(1);
        }
    }
    // Pile d'appels native : la faute tombe tout en bas de la pile du thread
    // (récursion trop profonde, variable locale trop grande). Sans cela :
    // SIGSEGV brut et image mémoire (core dump).
    if (agni_native_known) {
        uintptr_t a = (uintptr_t)addr;
        if (a >= agni_native_min && a < agni_native_lo + AGNI_STACK_OVERFLOW_WINDOW) {
            static const char msg[] =
                "\n🔥 [अग्नि-प्रमाद / Agni Panic] : Dépassement de la pile d'appels — récursion trop profonde, ou variable locale trop grande\n";
            ssize_t ignored = write(STDERR_FILENO, msg, sizeof(msg) - 1);
            (void)ignored;
            _exit(1);
        }
    }
    // Pas notre garde : restaurer le comportement par défaut et se re-déclencher.
    signal(sig, SIG_DFL);
    raise(sig);
}

// Mémorise les bornes de la pile native du thread courant et pose une pile
// de signal alternative : le gestionnaire SIGSEGV peut s'exécuter alors que
// la pile du thread est épuisée (SA_ONSTACK), et y reconnaître le
// débordement. La pile alternative est rendue à la sortie du thread
// (destructeur de clé spécifique au thread).
#define AGNI_ALTSTACK_BYTES (64u * 1024u)
static pthread_key_t agni_altstack_key;
static pthread_once_t agni_altstack_once = PTHREAD_ONCE_INIT;

static void agni_release_altstack(void* alt) {
    stack_t ss;
    memset(&ss, 0, sizeof(ss));
    ss.ss_flags = SS_DISABLE;
    sigaltstack(&ss, NULL);
    agni_mmap_release(alt, AGNI_ALTSTACK_BYTES);
}

static void agni_altstack_key_init(void) {
    (void)pthread_key_create(&agni_altstack_key, agni_release_altstack);
}

static void agni_prepare_overflow_detection(void) {
    if (agni_native_known) {
        return;
    }
    agni_native_known = 1;
    uintptr_t lo = 0;
#if defined(__APPLE__)
    uintptr_t high = (uintptr_t)pthread_get_stackaddr_np(pthread_self());
    uintptr_t size = (uintptr_t)pthread_get_stacksize_np(pthread_self());
    lo = high > size ? high - size : 0;
#elif defined(__linux__)
    pthread_attr_t attr;
    if (pthread_getattr_np(pthread_self(), &attr) == 0) {
        void* addr = NULL;
        size_t size = 0;
        if (pthread_attr_getstack(&attr, &addr, &size) == 0 && addr != NULL) {
            lo = (uintptr_t)addr;
        }
        pthread_attr_destroy(&attr);
    }
#endif
    if (lo == 0) {
        return;
    }
    agni_native_lo = lo;
    // La pile principale du processus croît vers le bas, jusqu'à sa limite :
    // tout ce qui est au-dessus de cette limite possible compte comme pile.
    uintptr_t growth = 1u << 30;
    struct rlimit rl;
    if (getrlimit(RLIMIT_STACK, &rl) == 0 && rl.rlim_cur != RLIM_INFINITY
        && rl.rlim_cur < growth) {
        growth = (uintptr_t)rl.rlim_cur;
    }
    agni_native_min = lo > growth ? lo - growth : 0;

    void* alt = agni_mmap_zero(AGNI_ALTSTACK_BYTES, "Impossible de réserver la pile de signal");
    stack_t ss;
    memset(&ss, 0, sizeof(ss));
    ss.ss_sp = alt;
    ss.ss_size = AGNI_ALTSTACK_BYTES;
    ss.ss_flags = 0;
    if (sigaltstack(&ss, NULL) != 0) {
        agni_mmap_release(alt, AGNI_ALTSTACK_BYTES);
        return;
    }
    (void)pthread_once(&agni_altstack_once, agni_altstack_key_init);
    (void)pthread_setspecific(agni_altstack_key, alt);
}

static void agni_install_guard_handler(void) {
    // Le gestionnaire est posé AVANT de marquer l'installation : échanger le
    // marqueur d'abord laissait une fenêtre où un second thread qui faute
    // retombait sur le comportement par défaut. Deux installations
    // concurrentes posent le même gestionnaire : inoffensif.
    if (atomic_load(&agni_guard_handler_installed) == 0) {
        struct sigaction sa;
        memset(&sa, 0, sizeof(sa));
        sa.sa_sigaction = agni_guardsegv_handler;
        sa.sa_flags = SA_SIGINFO | SA_ONSTACK;
        sigemptyset(&sa.sa_mask);
        if (sigaction(SIGSEGV, &sa, NULL) == 0) {
            atomic_store(&agni_guard_handler_installed, 1);
        }
    }
    agni_prepare_overflow_detection();
}

static uint64_t agni_page_size(void) {
    long ps = sysconf(_SC_PAGESIZE);
    return ps > 0 ? (uint64_t)ps : 4096;
}

static uint64_t agni_round_up_page(uint64_t bytes) {
    uint64_t page = agni_page_size();
    if (bytes > UINT64_MAX - (page - 1)) return 0;
    return (bytes + page - 1) / page * page;
}

// Allocation zéro-initialisée par mmap anonyme (pages à la demande) ; panique
// si la taille déborde ou si mmap échoue. Aucun malloc résiduel (TODO P2).
static void* agni_mmap_zero(uint64_t bytes, const char* what) {
    uint64_t total = agni_round_up_page(bytes ? bytes : 1);
    if (total == 0) agni_panic(what ? what : "Allocation Agni hors limites");
    int flags = MAP_PRIVATE | MAP_ANONYMOUS;
#ifdef __linux__
    flags |= MAP_NORESERVE;
#endif
    void* mem = mmap(NULL, (size_t)total, PROT_READ | PROT_WRITE, flags, -1, 0);
    if (mem == MAP_FAILED) agni_panic(what ? what : "Allocation Agni impossible (mmap)");
    return mem;
}

static void agni_mmap_release(void* ptr, uint64_t bytes) {
    if (ptr) munmap(ptr, (size_t)agni_round_up_page(bytes ? bytes : 1));
}

// Crée la zone mémoire d'une pile (mmap + page de garde).
static void agni_stack_init_one(AgniStack* st) {
    st->cap = AGNI_STACK_DEFAULT_CAP;
    uint64_t guard = agni_page_size();
    uint64_t total = st->cap + guard;
    void* mem = agni_mmap_zero(total, "Impossible d'allouer la pile de données Agni (Data Stack)");
    st->map_len = agni_round_up_page(total);
    st->guard_len = guard;
    if (mprotect((char*)mem + st->cap, guard, PROT_NONE) != 0) {
        st->guard_len = 0; // garde indisponible : les contrôles d'allocation restent
    }
    agni_install_guard_handler();
    st->base = (char*)mem;
    st->top = 0;
}

// Pile d'identifiant `id` du thread courant, créée paresseusement.
static AgniStack* agni_stack_get(int64_t id) {
    if (id < 0) {
        agni_panic("Identifiant de pile de données invalide");
    }
    if ((uint64_t)id >= agni_stacks_count) {
        uint64_t old = agni_stacks_count;
        uint64_t want = (uint64_t)id + 1;
        uint64_t nc = old ? old : 4;
        while (nc < want) {
            nc *= 2;
        }
        AgniStack* grown = (AgniStack*)agni_mmap_zero(
            (uint64_t)nc * sizeof(AgniStack),
            "Impossible d'allouer la liste des piles de données");
        // Première pile de ce thread : sa réservation sera rendue à sa sortie.
        if (old == 0) {
            (void)pthread_once(&agni_stacks_cleanup_once, agni_stacks_cleanup_init);
            (void)pthread_setspecific(agni_stacks_cleanup_key, (void*)1);
        }
        AgniStack* old_stacks = agni_stacks;
        uint64_t old_stacks_len = agni_stacks_map_len;
        if (old_stacks) {
            memcpy(grown, old_stacks, (size_t)old * sizeof(AgniStack));
        }
        memset(grown + old, 0, (size_t)(nc - old) * sizeof(AgniStack));
        /* Publier le nouveau tableau AVANT de libérer l'ancien : un
           lecteur concurrent (handler) ne doit jamais suivre un pointeur
           vers du dé-mappé. */
        agni_stacks = grown;
        agni_stacks_map_len = agni_round_up_page((uint64_t)nc * sizeof(AgniStack));
        agni_stacks_count = nc;
        if (old_stacks) {
            agni_mmap_release(old_stacks, old_stacks_len);
        }
    }
    AgniStack* st = &agni_stacks[id];
    if (st->base == NULL) {
        agni_stack_init_one(st);
    }
    return st;
}

// Globales par thread (P2 vague 7) : un slot alloué paresseusement par
// thread (TLS), une initialisation une fois par thread au premier
// agni_init (main comme tâches, via l'entrée du worker).
#define AGNI_GLOBAL_SLOTS 128
// Un initialiseur par globale, comme un slot par globale : le compilateur
// (`codegen::MAX_GLOBALS`) refuse au-delà, le programme ne doit pas pouvoir
// démarrer pour paniquer ici.
#define AGNI_GLOBAL_INITS_MAX AGNI_GLOBAL_SLOTS
static __thread void* agni_global_slots[AGNI_GLOBAL_SLOTS];
static __thread uint64_t agni_global_slot_map_len[AGNI_GLOBAL_SLOTS];
static __thread int agni_globals_ran = 0;
// Table des initialiseurs : processus-global, remplie par le code
// généré au démarrage du main, avant tout lancement de tâche.
static void (*agni_global_inits[AGNI_GLOBAL_INITS_MAX])(void);
static int agni_global_inits_count = 0;

void* agni_global_slot(int64_t id, uint64_t size) {
    if (id < 0 || id >= AGNI_GLOBAL_SLOTS) {
        agni_panic("global : identifiant hors limites");
    }
    void* p = agni_global_slots[id];
    if (!p) {
        uint64_t want = size ? size : 1;
        agni_global_slot_map_len[id] = agni_round_up_page(want);
        p = agni_mmap_zero(want, "global : allocation du slot impossible");
        agni_global_slots[id] = p;
    }
    return p;
}

void agni_register_global_init(void (*f)(void)) {
    if (agni_global_inits_count >= AGNI_GLOBAL_INITS_MAX) {
        agni_panic("global : trop d'initialiseurs");
    }
    agni_global_inits[agni_global_inits_count++] = f;
}

static void agni_run_global_inits(void) {
    if (agni_globals_ran) return;
    agni_globals_ran = 1;
    for (int i = 0; i < agni_global_inits_count; i++) {
        agni_global_inits[i]();
    }
}

// Retour longue distance (`return E from fn`, P3) : discriminant thread-local
// (0 = retour normal, >0 = identifiant de fonction cible) + tampon de valeur.
static __thread int64_t agni_longret_target = 0;
static __thread uint8_t agni_longret_buf[256];

void agni_longret_set(int64_t target_id, const void* val, int64_t size) {
    if (size < 0 || size > (int64_t)sizeof(agni_longret_buf)) {
        agni_panic("retour longue distance : taille de valeur hors limites (> 256 octets)");
    }
    if (val && size > 0) {
        memcpy(agni_longret_buf, val, (size_t)size);
    }
    agni_longret_target = target_id;
}

int64_t agni_longret_active(void) {
    return agni_longret_target;
}

void agni_longret_take(void* out, int64_t size) {
    if (out && size > 0 && size <= (int64_t)sizeof(agni_longret_buf)) {
        memcpy(out, agni_longret_buf, (size_t)size);
    }
    agni_longret_target = 0;
}

void agni_init(void) {
    (void)agni_stack_get(AGNI_STACK_COMMON_ID);
    agni_run_global_inits();
}

// Libère toutes les piles du thread courant (fin de tâche : voir agni_task_worker)
static void agni_stack_release(void) {
    for (uint64_t i = 0; i < agni_stacks_count; i++) {
        AgniStack* st = &agni_stacks[i];
        if (st->base != NULL && st->map_len > 0) {
            munmap(st->base, (size_t)st->map_len);
        }
    }
    agni_mmap_release(agni_stacks, agni_stacks_map_len);
    agni_stacks = NULL;
    agni_stacks_count = 0;
    agni_stacks_map_len = 0;
}

// Réservation virtuelle des piles rendue à la sortie de TOUT thread : un
// thread de l'hôte C qui appelle une fonction `export` (voir `agni_init`)
// prend la pile commune du runtime (1 Gio d'adresse virtuelle, pages à la
// demande) ; sans destructeur, chaque thread étranger terminé l'aurait
// gardée jusqu'à la fin du processus. Idempotent : les tâches libèrent déjà
// la leur à leur fin.
static void agni_stacks_cleanup(void* unused) {
    (void)unused;
    agni_stack_release();
}

static void agni_stacks_cleanup_init(void) {
    (void)pthread_key_create(&agni_stacks_cleanup_key, agni_stacks_cleanup);
}

static uint64_t agni_stack_save_on(AgniStack* st) {
    if (st->scope_depth >= AGNI_MAX_SCOPE_MARKS) {
        // Ignorer la marque fausserait योजय (push) et la jointure des tâches
        agni_panic("Trop de क्षेत्र (scopes) imbriqués : limite de 1024 niveaux dépassée");
    }
    st->marks[st->scope_depth].top = st->top;
    st->marks[st->scope_depth].ntasks = agni_tasks_len;
    st->scope_depth++;
    return st->top;
}

// Retire les marques d'indice >= depth de `st` ; joint les tâches lancées
// depuis la plus ancienne uniquement pour la pile commune (join_tasks).
static void agni_pop_marks_on(AgniStack* st, int64_t depth, int join_tasks) {
    if (depth < st->scope_depth) {
        if (join_tasks) {
            agni_task_join_from(st->marks[depth].ntasks);
        }
        st->scope_depth = depth;
    }
}

static void agni_stack_restore_on(AgniStack* st, uint64_t mark, int join_tasks) {
    if (mark > st->cap) {
        agni_panic("Marque de pile de données invalide (stack_restore)");
    }
    // Dépile les marques des scopes désormais terminés : toutes celles situées
    // au-dessus de la marque, puis UNE SEULE marque égale (celle du scope qui
    // se ferme). Deux क्षेत्र imbriqués sans allocation entre eux ont la même
    // marque : fermer l'intérieur ne doit pas fermer l'extérieur.
    int64_t depth = st->scope_depth;
    while (depth > 0 && st->marks[depth - 1].top > mark) {
        depth--;
    }
    if (depth > 0 && st->marks[depth - 1].top == mark) {
        depth--;
    }
    // Jointure des tâches AVANT de libérer la mémoire qu'elles pourraient lire
    agni_pop_marks_on(st, depth, join_tasks);
    st->top = mark;
}

static void* agni_stack_alloc_on(AgniStack* st, uint64_t bytes) {
    // Le pointeur retourné est aligné sur 8 octets (en-têtes i64, agrégats) :
    // on comble par du padding si le sommet est désaligné (ex. après une
    // श्रेणी d'éléments étroits). L'avancement est ensuite EXACTEMENT de
    // `bytes` octets : une श्रेणी de 1000 u8 occupe 1008 octets, pas 1016,
    // et l'extension en place de agni_array_push reste possible.
    uint64_t padding = (8 - (st->top & 7)) & 7;
    uint64_t start = st->top + padding;
    // Test sans débordement : on compare à l'espace restant (top <= cap).
    // La page de garde reste un filet pour les écritures directes du codegen.
    if (start > st->cap || bytes > st->cap - start) {
        agni_panic("Dépassement de capacité de la pile de données (Data Stack Overflow)");
    }
    void* ptr = (void*)(st->base + start);
    st->top = start + bytes;
    return ptr;
}

// --- API publique historique (pile commune, id 0) : signatures inchangées ---

uint64_t agni_stack_save(void) {
    return agni_stack_save_on(agni_stack_get(AGNI_STACK_COMMON_ID));
}

void agni_stack_restore(uint64_t mark) {
    agni_stack_restore_on(agni_stack_get(AGNI_STACK_COMMON_ID), mark, 1);
}

// Récupère la pile commune jusqu'à `mark` : ni dépilage des marques de
// क्षेत्र (scope_depth intact), ni jointure de tâches — contrairement à
// agni_stack_restore / agni_stack_restore_on ci-dessus. `mark` est un
// sommet (valeur rendue par agni_stack_used), pas un indice de marque.
// Utilisé à la fin d'une itération et au retour d'une fonction
// non-fuyante qui ne rend pas de valeur de Data Stack (sonde statique
// du typeur : aucune valeur allouée dans le corps ne survit au-delà).
void agni_stack_reclaim(uint64_t mark) {
    AgniStack* st = agni_stack_get(AGNI_STACK_COMMON_ID);
    if (mark > st->top) {
        agni_panic("Marque de récupération invalide (stack_reclaim)");
    }
    st->top = mark;
}

void* agni_stack_alloc(uint64_t bytes) {
    return agni_stack_alloc_on(agni_stack_get(AGNI_STACK_COMMON_ID), bytes);
}

// Formatage typé (P2 vague 8) : vsnprintf en deux passes sur l'arène de
// pile commune ; le tampon reste valide jusqu'au prochain rollback.
char* agni_format(const char* fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    va_list ap2;
    va_copy(ap2, ap);
    int n = vsnprintf(NULL, 0, fmt, ap2);
    va_end(ap2);
    if (n < 0) {
        va_end(ap);
        agni_panic("format : erreur de formatage");
    }
    char* buf = (char*)agni_stack_alloc((uint64_t)n + 1);
    vsnprintf(buf, (size_t)n + 1, fmt, ap);
    va_end(ap);
    return buf;
}

int64_t agni_stack_used(void) {
    return agni_stack_get(AGNI_STACK_COMMON_ID)->top;
}

// Profondeur courante de la pile fantôme de marques (pour la promotion au retour)
int64_t agni_mark_depth(void) {
    return agni_stack_get(AGNI_STACK_COMMON_ID)->scope_depth;
}

static void agni_truncate_marks(int64_t depth) {
    AgniStack* st = agni_stack_get(AGNI_STACK_COMMON_ID);
    if (depth >= 0 && depth <= st->scope_depth) {
        agni_pop_marks_on(st, depth, 1);
    }
}

// --- API par identifiant (étape 8, piles de variables `T[>..]`) ---

void* agni_stack_alloc_id(int64_t id, uint64_t bytes) {
    return agni_stack_alloc_on(agni_stack_get(id), bytes);
}

uint64_t agni_stack_top_id(int64_t id) {
    return agni_stack_get(id)->top;
}

// Ramène le sommet à une marque sauvegardée (sortie de portée d'une variable
// croissante) : ni jointure de tâches ni dépilage de marques de scope.
void agni_stack_set_top_id(int64_t id, uint64_t mark) {
    AgniStack* st = agni_stack_get(id);
    if (mark > st->cap) {
        agni_panic("Marque de pile de données invalide (stack_set_top)");
    }
    st->top = mark;
}

void agni_bounds_check(int64_t index, int64_t len) {
    if (index < 0 || index >= len) {
        char err[128];
        snprintf(err, sizeof(err), "Index hors limites : index %lld pour une taille de %lld", (long long)index, (long long)len);
        agni_panic(err);
    }
}

// Chaînes sur octets (étape 11) : une chaîne est un tableau d'octets
// (`u8[>..]` = en-tête + données sur la pile commune pour les valeurs
// construites ; `const u8[:]` = vue sur des données statiques). Les
// helpers échangent entre vues (pointeur, longueur en octets), tableaux
// en-tête et chaînes C NUL-terminées (API fichiers/parsing/printf).

// Enveloppe `len` octets dans un tableau en-tête [len][données][0] (pile commune ;
// l'octet supplémentaire après les données permet l'usage en chaîne C).
static int64_t* agni_bytes_wrap(const uint8_t* p, int64_t len, uint64_t elem_size) {
    if (len < 0 || (elem_size > 0 && (uint64_t)len > (UINT64_MAX - 16) / elem_size)) {
        agni_panic("Chaîne de taille invalide");
    }
    uint64_t bytes = 8 + (uint64_t)len * elem_size;
    int64_t* arr = (int64_t*)agni_stack_alloc(bytes + 1);
    arr[0] = len;
    if (len > 0 && p != NULL) {
        memcpy(arr + 1, p, (size_t)(len * (int64_t)elem_size));
    }
    ((char*)(arr + 1))[(size_t)(len * (int64_t)elem_size)] = '\0';
    return arr;
}

int64_t* agni_array_from_bytes(const uint8_t* p, int64_t len, uint64_t elem_size) {
    return agni_bytes_wrap(p, len, elem_size);
}

int64_t* agni_bytes_to_shreni(const uint8_t* p, int64_t len) {
    return agni_bytes_wrap(p, len, 1);
}

int64_t* agni_cstr_to_shreni(const char* s) {
    if (!s) s = "";
    return agni_bytes_wrap((const uint8_t*)s, (int64_t)strlen(s), 1);
}

// Copie NUL-terminée sur la pile commune (pour les API C : fichiers, parsing, printf %s).
char* agni_bytes_to_cstr(const uint8_t* p, int64_t len) {
    if (len < 0) len = 0;
    char* res = (char*)agni_stack_alloc((uint64_t)len + 1);
    if (len > 0) {
        memcpy(res, p, (size_t)len);
    }
    res[len] = '\0';
    return res;
}

// Concaténation de deux vues d'octets -> nouveau tableau en-tête.
int64_t* agni_bytes_concat(const uint8_t* a, int64_t alen, const uint8_t* b, int64_t blen) {
    if (alen < 0 || blen < 0 || alen > INT64_MAX - blen) {
        agni_panic("Concaténation de chaînes : taille invalide");
    }
    int64_t total = alen + blen;
    int64_t* arr = agni_bytes_wrap(NULL, total, 1);
    uint8_t* dst = (uint8_t*)(arr + 1);
    if (alen > 0) memcpy(dst, a, (size_t)alen);
    if (blen > 0) memcpy(dst + alen, b, (size_t)blen);
    return arr;
}

// Comparaison lexicographique d'octets (signe façon strcmp).
int64_t agni_bytes_cmp(const uint8_t* a, int64_t alen, const uint8_t* b, int64_t blen) {
    if (alen < 0) alen = 0;
    if (blen < 0) blen = 0;
    int64_t n = alen < blen ? alen : blen;
    int c = n > 0 ? memcmp(a, b, (size_t)n) : 0;
    if (c != 0) return c < 0 ? -1 : 1;
    if (alen == blen) return 0;
    return alen < blen ? -1 : 1;
}

int64_t agni_bytes_contains(const uint8_t* hay, int64_t hlen, const uint8_t* needle, int64_t nlen) {
    if (nlen <= 0) return 1;
    if (hlen < nlen) return 0;
    for (int64_t i = 0; i + nlen <= hlen; i++) {
        if (memcmp(hay + i, needle, (size_t)nlen) == 0) return 1;
    }
    return 0;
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

// Version non paniquante de agni_dashamsha_patha pour
// `string_parse_float` : couverture complète requise, débordement vers
// ±inf rejeté (sous-flux accepté tel quel). La syntaxe (décimale pure,
// sans hex/inf/nan) est validée par l'appelant Agni.
double agni_strtod_checked(const char* s, int64_t* ok) {
    *ok = 0;
    if (!s) {
        return 0.0;
    }
    const char* norm = agni_normalize_devanagari_digits(s);
    const char* p = norm;
    agni_skip_ws(&p);
    if (!*p) {
        return 0.0;
    }
    char* end = NULL;
    errno = 0;
    double v = strtod(p, &end);
    if (end == p) {
        return 0.0;
    }
    const char* q = end;
    agni_skip_ws(&q);
    if (*q != '\0') {
        return 0.0;
    }
    if (errno == ERANGE && isinf(v)) {
        return 0.0;
    }
    *ok = 1;
    return v;
}

int64_t agni_float_is_finite(double x) {
    return isfinite(x) ? 1 : 0;
}

// Plus courte représentation décimale relisant bit à bit la même valeur
// (pour JSON : pas de perte à six décimales fixes).
char* agni_format_float_shortest(double v) {
    char tmp[64];
    if (!isfinite(v)) {
        return "";
    }
    for (int prec = 1; prec <= 17; prec++) {
        snprintf(tmp, sizeof(tmp), "%.*g", prec, v);
        double back = strtod(tmp, NULL);
        uint64_t a, b;
        memcpy(&a, &v, 8);
        memcpy(&b, &back, 8);
        if (a == b) {
            break;
        }
    }
    size_t len = strlen(tmp);
    char* buf = (char*)agni_stack_alloc((uint64_t)len + 1);
    memcpy(buf, tmp, len + 1);
    return buf;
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

// Tableau dyn-borné `T[..]` (P2 vague 12) : allocation
// [len i64][cap i64][cap éléments] exactement dimensionnée à la
// capacité, zéro-initialisée ; l'adresse ne bouge jamais (push en place).
int64_t* agni_array_new_dyn(int64_t len, int64_t cap, uint64_t elem_size) {
    if (len < 0 || cap < len) {
        agni_panic("T[..] : longueur/capacité invalide à la construction");
    }
    if (elem_size == 0) {
        agni_panic("Taille d'élément nulle interdite");
    }
    if ((uint64_t)cap > (UINT64_MAX - 16) / elem_size) {
        agni_panic("T[..] : taille de tableau trop grande (débordement)");
    }
    uint64_t bytes = 16 + (uint64_t)cap * elem_size;
    int64_t* arr = (int64_t*)agni_stack_alloc(bytes);
    arr[0] = len;
    arr[1] = cap;
    memset(arr + 2, 0, (size_t)cap * elem_size);
    return arr;
}

int64_t* agni_array_from_bytes_dyn(const uint8_t* p, int64_t len, int64_t cap, uint64_t elem_size) {
    int64_t* arr = agni_array_new_dyn(len, cap, elem_size);
    if (len > 0) {
        memcpy(arr + 2, p, (size_t)len * elem_size);
    }
    return arr;
}

// Clone (recopie de la pile) d'une श्रेणी / `T[>..<]` : nouvelle pile de
// capacité exacte sur la pile courante, en-tête recopié, éléments memcpy.
// Les éléments porteurs de poignées de tableau sont reclonés par le code
// généré (récursion à la compilation, voir `emit_capture_value`).
int64_t* agni_array_clone(int64_t* src, uint64_t elem_size) {
    if (!src) {
        agni_panic("Clone d'un tableau nul");
    }
    int64_t len = src[0];
    if (len < 0 || elem_size == 0
        || (uint64_t)len > (UINT64_MAX - 8) / elem_size) {
        agni_panic("Clone de श्रेणी : taille invalide");
    }
    int64_t* dst = agni_array_new(len, elem_size);
    if (len > 0) {
        memcpy(dst + 1, src + 1, (size_t)len * elem_size);
    }
    return dst;
}

// Clone d'un tableau dyn-borné `T[..]` : len et cap recopiés, éléments memcpy
// (toute la capacité, comme la construction depuis un borné).
int64_t* agni_array_clone_dyn(int64_t* src, uint64_t elem_size) {
    if (!src) {
        agni_panic("Clone d'un tableau nul");
    }
    int64_t len = src[0];
    int64_t cap = src[1];
    if (len < 0 || cap < len || elem_size == 0
        || (uint64_t)cap > (UINT64_MAX - 16) / elem_size) {
        agni_panic("Clone de T[..] : taille invalide");
    }
    int64_t* dst = agni_array_new_dyn(len, cap, elem_size);
    if (cap > 0) {
        memcpy(dst + 2, src + 2, (size_t)cap * elem_size);
    }
    return dst;
}

// Longueurs varint `T[varint]` : en-tête LEB128 non signé (1 à 10 octets)
// dans une zone réservée de 16 octets, données à +16 — ainsi chaque élément
// reste aligné sur son alignement naturel (8 au plus) malgré l'en-tête.
#define AGNI_VARINT_HDR 16
static int64_t agni_varint_decode_len(const uint8_t* p) {
    uint64_t v = 0;
    for (int i = 0; i < 10; i++) {
        uint8_t b = p[i];
        if (i == 9 && (b & 0x80) != 0) {
            agni_panic("u8[varint] : en-tête de longueur invalide (>10 octets)");
        }
        if (i == 9 && (b & 0x7f) > 1) {
            agni_panic("u8[varint] : longueur hors limites");
        }
        v |= (uint64_t)(b & 0x7f) << (7 * i);
        if ((b & 0x80) == 0) {
            if (v > (uint64_t)INT64_MAX) {
                agni_panic("u8[varint] : longueur hors limites");
            }
            return (int64_t)v;
        }
    }
    agni_panic("u8[varint] : en-tête de longueur invalide");
    return 0;
}

static int64_t* agni_varint_wrap(const uint8_t* p, int64_t len) {
    if (len < 0 || (uint64_t)len > UINT64_MAX - AGNI_VARINT_HDR) {
        agni_panic("u8[varint] : taille invalide");
    }
    uint64_t bytes = AGNI_VARINT_HDR + (uint64_t)len;
    int64_t* arr = (int64_t*)agni_stack_alloc(bytes);
    uint8_t* hdr = (uint8_t*)arr;
    memset(hdr, 0, AGNI_VARINT_HDR);
    uint64_t v = (uint64_t)len;
    for (int i = 0; i < 10; i++) {
        uint8_t b = (uint8_t)(v & 0x7f);
        v >>= 7;
        if (v) b |= 0x80;
        hdr[i] = b;
        if (!v) break;
    }
    if (len > 0) {
        memcpy(hdr + AGNI_VARINT_HDR, p, (size_t)len);
    }
    return arr;
}

int64_t agni_varint_len(int64_t* arr) {
    if (!arr) return 0;
    return agni_varint_decode_len((const uint8_t*)arr);
}

int64_t* agni_varint_from_bytes(const uint8_t* p, int64_t len) {
    return agni_varint_wrap(p, len);
}

int64_t* agni_varint_clone(int64_t* arr) {
    if (!arr) {
        return agni_varint_wrap(NULL, 0);
    }
    int64_t len = agni_varint_len(arr);
    return agni_varint_wrap((const uint8_t*)arr + AGNI_VARINT_HDR, len);
}

// Variante taille d'élément quelconque (T[varint], P3) : l'en-tête code le
// nombre d'éléments, les données suivent à +AGNI_VARINT_HDR, `elem_size` octets chacun.
int64_t* agni_varint_from_elems(const uint8_t* p, int64_t count, int64_t elem_size) {
    if (count < 0 || elem_size <= 0) {
        agni_panic("T[varint] : taille invalide");
    }
    if ((uint64_t)count > (UINT64_MAX - AGNI_VARINT_HDR) / (uint64_t)elem_size) {
        agni_panic("T[varint] : taille invalide");
    }
    uint64_t bytes = AGNI_VARINT_HDR + (uint64_t)count * (uint64_t)elem_size;
    int64_t* arr = (int64_t*)agni_stack_alloc(bytes);
    uint8_t* hdr = (uint8_t*)arr;
    memset(hdr, 0, AGNI_VARINT_HDR);
    uint64_t v = (uint64_t)count;
    for (int i = 0; i < 10; i++) {
        uint8_t b = (uint8_t)(v & 0x7f);
        v >>= 7;
        if (v) b |= 0x80;
        hdr[i] = b;
        if (!v) break;
    }
    if (count > 0) {
        memcpy(hdr + AGNI_VARINT_HDR, p, (size_t)count * (size_t)elem_size);
    }
    return arr;
}

int64_t* agni_varint_clone_sized(int64_t* arr, int64_t elem_size) {
    if (!arr) {
        return agni_varint_wrap(NULL, 0);
    }
    int64_t count = agni_varint_len(arr);
    return agni_varint_from_elems((const uint8_t*)arr + AGNI_VARINT_HDR, count, elem_size);
}

uint8_t* agni_varint_elem_sized(int64_t* arr, int64_t idx, int64_t elem_size) {
    int64_t count = agni_varint_len(arr);
    if (idx < 0 || idx >= count) {
        agni_panic("T[varint] : index hors limites");
    }
    return (uint8_t*)arr + AGNI_VARINT_HDR + (uint64_t)idx * (uint64_t)elem_size;
}

int64_t* agni_promote_clone_varint_sized(int64_t* arr, uint64_t entry_top, int64_t elem_size) {
    if (!arr) {
        return NULL;
    }
    if (elem_size <= 0) {
        agni_panic("T[varint] : taille d'élément invalide");
    }
    int64_t count = agni_varint_len(arr);
    if ((uint64_t)count > (UINT64_MAX - AGNI_VARINT_HDR) / (uint64_t)elem_size) {
        agni_panic("T[varint] : taille invalide");
    }
    AgniStack* common = agni_stack_get(AGNI_STACK_COMMON_ID);
    const char* v = (const char*)arr;
    if (v >= common->base && v < common->base + entry_top) {
        return arr;
    }
    uint64_t bytes = AGNI_VARINT_HDR + (uint64_t)count * (uint64_t)elem_size;
    char* res = (char*)agni_stack_alloc(bytes);
    memcpy(res, arr, bytes);
    return (int64_t*)res;
}

uint8_t* agni_varint_elem(int64_t* arr, int64_t idx) {
    int64_t len = agni_varint_len(arr);
    if (idx < 0 || idx >= len) {
        agni_panic("u8[varint] : index hors limites");
    }
    return (uint8_t*)arr + AGNI_VARINT_HDR + idx;
}

int64_t* agni_promote_clone_varint(int64_t* arr, uint64_t entry_top) {
    if (!arr) {
        return NULL;
    }
    int64_t len = agni_varint_len(arr);
    AgniStack* common = agni_stack_get(AGNI_STACK_COMMON_ID);
    const char* v = (const char*)arr;
    if (v >= common->base && v < common->base + entry_top) {
        return arr;
    }
    uint64_t bytes = AGNI_VARINT_HDR + (uint64_t)len;
    char* res = (char*)agni_stack_alloc(bytes);
    memcpy(res, arr, bytes);
    return (int64_t*)res;
}

// Scalaire `varint` (P2 vague 16) : LEB128 non signé explicite.
// Encodage : 1 à 10 octets dans une nouvelle श्रेणी[u8].
// Décodage : préfixe seulement ; 0 consommé si tronqué/débordant.
int64_t* agni_varint_encode(uint64_t v) {
    uint8_t tmp[10];
    int n = 0;
    do {
        uint8_t b = (uint8_t)(v & 0x7f);
        v >>= 7;
        if (v) b |= 0x80;
        tmp[n++] = b;
    } while (v);
    return agni_bytes_wrap(tmp, n, 1);
}

int64_t agni_varint_decode_bytes(const uint8_t* p, int64_t len, uint64_t* out) {
    if (!p || len <= 0 || !out) return 0;
    uint64_t v = 0;
    for (int i = 0; i < 10; i++) {
        if (i >= len) return 0;
        uint8_t b = p[i];
        if (i == 9 && ((b & 0x80) != 0 || (b & 0x7f) > 1)) return 0;
        v |= (uint64_t)(b & 0x7f) << (7 * i);
        if ((b & 0x80) == 0) {
            *out = v;
            return i + 1;
        }
    }
    return 0;
}

// Formatage flottant décimal exact via snprintf("%.*f") : gère NaN, ±Inf et
// les magnitudes hors i64 (l'ancien algorithme Agni débordait en i64).
// Le résultat est une chaîne C sur la pile de données (bornée par len+1).
char* agni_format_float_dec(double v, int64_t dec) {
    if (dec < 0) dec = 0;
    if (dec > 15) dec = 15;
    int len = snprintf(NULL, 0, "%.*f", (int)dec, v);
    if (len < 0) return "";
    char* buf = (char*)agni_stack_alloc((uint64_t)len + 1);
    snprintf(buf, (size_t)len + 1, "%.*f", (int)dec, v);
    return buf;
}

// Bits flottants <-> octets (P2 vague 25) : memcpy + permutation LE/BE.
int64_t* agni_f64_bytes(double v, int64_t little_endian) {
    uint64_t bits;
    memcpy(&bits, &v, 8);
    uint8_t tmp[8];
    for (int i = 0; i < 8; i++) {
        int shift = little_endian ? i * 8 : (7 - i) * 8;
        tmp[i] = (uint8_t)((bits >> shift) & 0xff);
    }
    return agni_bytes_wrap(tmp, 8, 1);
}

int64_t agni_f64_from_bytes(const uint8_t* p, int64_t len, int64_t offset, int64_t little_endian, double* out) {
    if (!p || !out || offset < 0 || len < 8 || offset > len - 8) return 0;
    uint64_t bits = 0;
    for (int i = 0; i < 8; i++) {
        int shift = little_endian ? i * 8 : (7 - i) * 8;
        bits |= (uint64_t)p[offset + i] << shift;
    }
    memcpy(out, &bits, 8);
    return 1;
}

// Arguments du programme : tableau de chaînes (chaque élément est un
// tableau d'octets en-tête, étape 11) ; [0] est le chemin du programme.
int64_t* agni_args(void) {
    agni_init();
    int64_t n = (agni_argc > 0) ? (int64_t)agni_argc : 0;
    int64_t* arr = agni_array_new(n, sizeof(int64_t));
    for (int64_t i = 0; i < n; i++) {
        arr[1 + i] = (int64_t)(intptr_t)agni_cstr_to_shreni(agni_argv[i]);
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

    // Champs श्रेणी d'une रूपम् sur la pile commune (id 0) : extension en
    // place si le tableau est au sommet, repli par recopie sinon. Les
    // variables locales `T[>..]` ont leur propre pile et passent par
    // `agni_array_push_id` sans jamais recopier.
    AgniStack* common = (agni_stacks_count > 0) ? &agni_stacks[AGNI_STACK_COMMON_ID] : NULL;
    if (common != NULL && common->base != NULL
        && arr_start >= common->base
        && arr_start < common->base + common->cap) {
        uint64_t arr_end_off = (uint64_t)(arr_start - common->base) + arr_bytes;
        // Marque de scope la plus profonde encore active
        uint64_t floor_off = (common->scope_depth > 0)
            ? common->marks[common->scope_depth - 1].top
            : 0;
        if (floor_off >= arr_end_off) {
            agni_panic("योजय (push) interdit : la श्रेणी précède le क्षेत्र (scope) actif ; "
                       "déclarez le tableau à l'intérieur du क्षेत्र pour pouvoir l'étendre");
        }
        if (arr_end_off == common->top) {
            // Extension en place : avancement exact de elem_size octets,
            // sans padding d'alignement (le prochain agni_stack_alloc
            // comblera si nécessaire).
            if (elem_size > common->cap - common->top) {
                agni_panic("Dépassement de capacité de la pile de données (Data Stack Overflow)");
            }
            common->top += elem_size;
            arr[0] = len + 1;
            return arr;
        }
    }

    // Repli : recopie complète sur la pile de données (sémantique d'arène, zéro free)
    int64_t* res = agni_array_new(len + 1, elem_size);
    memcpy(res + 1, arr + 1, (size_t)len * elem_size);
    return res;
}


// ---------------------------------------------------------------------------
// Rétrécissement (P2 vague 2) : pop / clear / resize / cap
// ---------------------------------------------------------------------------

// Localise la pile qui possède `arr` (les piles sont disjointes) ; NULL si
// le tableau n'est sur aucune pile connue du thread.
static AgniStack* agni_array_stack_of(int64_t* arr, uint64_t* off_out) {
    for (uint64_t i = 0; i < agni_stacks_count; i++) {
        AgniStack* st = &agni_stacks[i];
        if (st->base && (char*)arr >= st->base && (char*)arr < st->base + st->cap) {
            if (off_out) *off_out = (uint64_t)((char*)arr - st->base);
            return st;
        }
    }
    return NULL;
}

// Fixe la longueur d'un tableau à `new_len` et renvoie l'en-tête (nouveau
// pointeur si une recopie a eu lieu lors d'une croissance hors sommet).
// Croissance : en place si le tableau est au sommet de sa pile (les cases
// ajoutées sont mises à zéro), sinon recopie complète sur la pile commune
// (champs hors sommet) — une pile propre hors sommet est une erreur
// interne, son invariant est le sommet. Rétrécissement : sommet ramené si
// le tableau est au sommet, sinon seul l'en-tête change (arène).
int64_t* agni_array_set_len(int64_t* arr, int64_t new_len, uint64_t elem_size) {
    if (!arr) {
        agni_panic("resize / pop / clear sur un tableau nul (Null pointer)");
    }
    if (elem_size == 0) {
        agni_panic("Taille d'élément nulle interdite");
    }
    if (new_len < 0) {
        agni_panic("resize : taille négative interdite");
    }
    int64_t old_len = arr[0];
    if (old_len < 0) {
        agni_panic("resize : taille de श्रेणी invalide");
    }
    if (new_len == old_len) {
        return arr;
    }
    if ((uint64_t)new_len > (UINT64_MAX - 8) / elem_size) {
        agni_panic("resize : taille de श्रेणी trop grande (débordement)");
    }
    uint64_t arr_off = 0;
    AgniStack* st = agni_array_stack_of(arr, &arr_off);
    uint64_t old_bytes = 8 + (uint64_t)old_len * elem_size;
    if (new_len > old_len) {
        if (st && arr_off + old_bytes == st->top) {
            int is_common = (st == &agni_stacks[AGNI_STACK_COMMON_ID]);
            if (is_common) {
                uint64_t floor_off = (st->scope_depth > 0)
                    ? st->marks[st->scope_depth - 1].top
                    : 0;
                if (floor_off >= arr_off + old_bytes) {
                    agni_panic("resize interdit : la श्रेणी précède le क्षेत्र (scope) actif ; "
                               "déclarez le tableau à l'intérieur du क्षेत्र pour pouvoir l'étendre");
                }
            }
            uint64_t delta = (uint64_t)(new_len - old_len) * elem_size;
            if (delta > st->cap - st->top) {
                agni_panic("Dépassement de capacité de la pile de données (Data Stack Overflow)");
            }
            memset((char*)arr + old_bytes, 0, (size_t)delta);
            st->top += delta;
            arr[0] = new_len;
            return arr;
        }
        if (st && st != &agni_stacks[AGNI_STACK_COMMON_ID]) {
            agni_panic("resize : erreur interne du compilateur (tableau propre absent du sommet)");
        }
        int64_t* res = agni_array_new(new_len, elem_size);
        memcpy(res + 1, arr + 1, (size_t)old_len * elem_size);
        return res;
    }
    if (st && arr_off + old_bytes == st->top) {
        st->top -= (uint64_t)(old_len - new_len) * elem_size;
    }
    arr[0] = new_len;
    return arr;
}

// Capacité d'un tableau : nombre d'éléments logeables depuis son en-tête
// jusqu'au sommet courant de sa pile (pour une variable propre au sommet,
// c'est sa longueur ; pour un champ au sommet, l'espace libre aligné).
int64_t agni_array_cap(int64_t* arr, uint64_t elem_size) {
    if (!arr) return 0;
    if (elem_size == 0) return arr[0];
    uint64_t arr_off = 0;
    AgniStack* st = agni_array_stack_of(arr, &arr_off);
    if (!st || st->top < arr_off + 8) return arr[0];
    uint64_t room = st->top - (arr_off + 8);
    return (int64_t)(room / elem_size);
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
    AgniStack* common = agni_stack_get(AGNI_STACK_COMMON_ID);
    if (entry_top > common->top) {
        agni_panic("Promotion au retour : niveau d'entrée de pile invalide");
    }
    const char* v = (const char*)val;
    agni_truncate_marks(marks0);                      // retire les marques de la fonction (+ jointure)
    // Déjà sous le niveau d'entrée de la fonction : pas de copie
    if (v >= common->base && v < common->base + entry_top) {
        common->top = entry_top;
        return (void*)val;
    }
    common->top = entry_top;                  // rollback au niveau d'entrée
    char* res = (char*)agni_stack_alloc(bytes);       // réallocation au niveau appelant
    memmove(res, val, bytes);                         // recouvrement possible
    return res;
}

// Pousse un élément (non initialisé) sur la pile propre d'une variable
// `T[>..]` : avancement exact, jamais de recopie — l'adresse de l'en-tête
// (et donc des éléments) est stable pour toute la durée de vie de la variable.
// Le codegen écrit ensuite la valeur à l'ancien indice.
int64_t* agni_array_push_id(int64_t id, int64_t* arr, uint64_t elem_size) {
    if (!arr) {
        agni_panic("Tentative d'ajout (योजय / push) dans un tableau nul (Null pointer)");
    }
    if (elem_size == 0) {
        agni_panic("Taille d'élément nulle interdite");
    }
    AgniStack* st = agni_stack_get(id);
    int64_t len = arr[0];
    if (len < 0 || len == INT64_MAX
        || (uint64_t)(len + 1) > (UINT64_MAX - 8) / elem_size) {
        agni_panic("योजय (push) : taille de श्रेणी invalide");
    }
    char* arr_start = (char*)arr;
    if (arr_start < st->base || arr_start >= st->base + st->cap) {
        agni_panic("योजय (push) : erreur interne du compilateur (tableau hors de sa pile propre)");
    }
    uint64_t arr_off = (uint64_t)(arr_start - st->base);
    uint64_t arr_end = arr_off + 8 + (uint64_t)len * elem_size;
    if (arr_end != st->top) {
        agni_panic("योजय (push) : erreur interne du compilateur (tableau absent du sommet de sa pile propre)");
    }
    if (elem_size > st->cap - st->top) {
        agni_panic("Dépassement de capacité de la pile de données (Data Stack Overflow)");
    }
    st->top += elem_size;
    arr[0] = len + 1;
    return arr;
}

// Recopie un tableau (src, représentation commune) sur la pile propre d'une
// variable, en ramenant d'abord le sommet de cette pile à `saved_top`
// (réaffectation : l'ancien contenu est écrasé). Renvoie le nouvel en-tête.
int64_t* agni_array_reset_to_stack(int64_t id, uint64_t saved_top, int64_t* src, uint64_t elem_size) {
    if (!src) {
        agni_panic("Copie vers une pile de variable : source nulle");
    }
    if (elem_size == 0 || src[0] < 0
        || (uint64_t)src[0] > (UINT64_MAX - 8) / elem_size) {
        agni_panic("Copie vers une pile de variable : taille invalide");
    }
    AgniStack* st = agni_stack_get(id);
    if (saved_top > st->cap) {
        agni_panic("Copie vers une pile de variable : marque invalide");
    }
    uint64_t bytes = 8 + (uint64_t)src[0] * elem_size;
    st->top = saved_top;
    char* res = (char*)agni_stack_alloc_on(st, bytes);
    memmove(res, src, bytes);
    return (int64_t*)res;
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

// Promotion récursive en deux phases (étape 13) : pour toute valeur contenant
// des pointeurs vers la Data Stack (रूपम्, जाति, श्रेणी imbriquées, tableaux fixes).
// Phase 1 (`agni_promote_begin` .. clones ..) recopie les sous-allocations vivantes
// dans la zone de transit `[stage_base, common->top)`.
// Phase 2 (`agni_promote_finish`) déplace `[stage_base, common->top)` vers
// `(entry_top + 7) & ~7` ; les pointeurs stockés dans la valeur ou ses enfants ont
// déjà été décalés de `- (stage_base - dest_top)`.
uint64_t agni_promote_begin(uint64_t entry_top, int64_t marks0) {
    AgniStack* common = agni_stack_get(AGNI_STACK_COMMON_ID);
    if (entry_top > common->top) {
        agni_panic("Promotion au retour : niveau d'entrée de pile invalide");
    }
    agni_truncate_marks(marks0);
    uint64_t padding = (8 - (common->top & 7)) & 7;
    if (padding > common->cap - common->top) {
        agni_panic("Dépassement de capacité de la pile de données (Data Stack Overflow)");
    }
    common->top += padding;
    return common->top;
}

// Promotion d'un `T[..]` : copie `16 + cap × taille` octets (la capacité
// est observable, elle survit au retour).
static void agni_check_dyn(const int64_t* arr, uint64_t elem_size, const char* what) {
    if (!arr) {
        agni_panic(what);
    }
    if (elem_size == 0 || arr[0] < 0 || arr[1] < arr[0]
        || (uint64_t)arr[1] > (UINT64_MAX - 16) / elem_size) {
        agni_panic("Promotion d'un T[..] de taille invalide");
    }
}

int64_t* agni_promote_clone_dyn(int64_t* arr, uint64_t elem_size, uint64_t entry_top) {
    if (!arr) {
        return NULL;
    }
    agni_check_dyn(arr, elem_size, "Promotion d'un T[..] nul au retour (Null pointer)");
    AgniStack* common = agni_stack_get(AGNI_STACK_COMMON_ID);
    const char* v = (const char*)arr;
    if (v >= common->base && v < common->base + entry_top) {
        return arr;
    }
    uint64_t bytes = 16 + (uint64_t)arr[1] * elem_size;
    char* res = (char*)agni_stack_alloc(bytes);
    memcpy(res, arr, bytes);
    return (int64_t*)res;
}


int64_t* agni_promote_clone_array(int64_t* arr, uint64_t elem_size, uint64_t entry_top) {
    // Slot creux (élément nul d'un tableau clairsemé) : NULL se clone
    // en NULL, le chemin inchangé du helper saute l'ajustement delta.
    if (!arr) {
        return NULL;
    }
    if (elem_size == 0 || arr[0] < 0
        || (uint64_t)arr[0] > (UINT64_MAX - 8) / elem_size) {
        agni_panic("Promotion d'une श्रेणी de taille invalide");
    }
    AgniStack* common = agni_stack_get(AGNI_STACK_COMMON_ID);
    const char* v = (const char*)arr;
    if (v >= common->base && v < common->base + entry_top) {
        return arr;
    }
    uint64_t bytes = 8 + (uint64_t)arr[0] * elem_size;
    char* res = (char*)agni_stack_alloc(bytes);
    memcpy(res, arr, bytes);
    return (int64_t*)res;
}

void agni_promote_finish(uint64_t entry_top, uint64_t stage_base) {
    AgniStack* common = agni_stack_get(AGNI_STACK_COMMON_ID);
    if (stage_base < entry_top || stage_base > common->top) {
        agni_panic("Promotion au retour : plage temporaire invalide");
    }
    uint64_t copied = common->top - stage_base;
    if (copied == 0) {
        common->top = entry_top;
        return;
    }
    uint64_t dest_top = (entry_top + 7) & ~7ULL;
    if (stage_base > dest_top) {
        memmove(common->base + dest_top, common->base + stage_base, copied);
    }
    common->top = dest_top + copied;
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
    void* result_buf;         // copie tas du résultat plat (pratijna<T>)
    int64_t result_size;      // octets du résultat (≥ 1)
    uint64_t result_map_len;  // octets mappés du tampon de résultat
    uint64_t map_len;         // octets mappés de la structure de tâche
    int joined;               // lu/écrit uniquement par le thread propriétaire
} agni_task_t;

static __thread agni_task_t** agni_tasks = NULL;
static __thread int64_t agni_tasks_cap = 0;
static __thread uint64_t agni_tasks_map_len = 0;
static __thread char* agni_line_buf = NULL;
static __thread uint64_t agni_line_cap = 0; // octets mappés
// (agni_tasks_len est déclaré en tête de fichier : utilisé par agni_stack_save)

// Environnement de tâche et snapshot de résultat : mmap avec en-tête de
// 16 octets (longueur mappée) ; le pointeur rendu reste aligné 16 octets.
void* agni_env_alloc(uint64_t bytes) {
    if (bytes == 0) bytes = 8;
    if (bytes > UINT64_MAX - 16) {
        agni_panic("Échec d'allocation d'environnement asynchrone");
    }
    uint64_t total = agni_round_up_page(bytes + 16);
    if (total == 0) {
        agni_panic("Échec d'allocation d'environnement asynchrone");
    }
    char* base = (char*)agni_mmap_zero(
        total, "Échec d'allocation d'environnement asynchrone");
    memcpy(base, &total, sizeof(total));
    return base + 16;
}

void agni_env_free(void* ptr) {
    if (!ptr) return;
    char* base = (char*)ptr - 16;
    uint64_t total = 0;
    memcpy(&total, base, sizeof(total));
    munmap(base, (size_t)total);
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
    agni_init(); // piles + initialisation des globales de ce thread
    void* res = t->fn(t->arg);
    if (res && t->result_buf) {
        memcpy(t->result_buf, res, (size_t)t->result_size);
    }
    agni_env_free(res);
    // Concurrence structurée : les sous-tâches lancées par cette tâche sont
    // jointes avant de libérer la pile de données qu'elles peuvent lire.
    agni_task_join_from(0);
    agni_mmap_release(agni_tasks, agni_tasks_map_len);
    agni_tasks = NULL;
    agni_tasks_cap = 0;
    agni_tasks_map_len = 0;
    agni_tasks_len = 0;
    // Nettoyage des slots de globales thread-locaux
    for (int gi = 0; gi < AGNI_GLOBAL_SLOTS; gi++) {
        if (agni_global_slots[gi]) {
            agni_mmap_release(agni_global_slots[gi], agni_global_slot_map_len[gi]);
            agni_global_slots[gi] = NULL;
            agni_global_slot_map_len[gi] = 0;
        }
    }
    agni_globals_ran = 0;
    if (agni_line_buf) {
        agni_mmap_release(agni_line_buf, agni_line_cap);
        agni_line_buf = NULL;
        agni_line_cap = 0;
    }
    // Nettoyage de la pile de données thread-locale (mmap)
    agni_stack_release();
    return NULL;
}

agni_task_t* agni_task_spawn(void* (*fn)(void*), void* arg, int64_t result_size) {
    if (!fn) agni_panic("Lancement d'une tâche sans fonction (Null pointer)");
    if (result_size <= 0) result_size = 8;
    // Réserver la place dans la liste AVANT de créer le thread
    if (agni_tasks_len == agni_tasks_cap) {
        int64_t new_cap = (agni_tasks_cap == 0) ? 8 : agni_tasks_cap * 2;
        agni_task_t** grown = (agni_task_t**)agni_mmap_zero(
            (uint64_t)new_cap * sizeof(agni_task_t*),
            "Échec d'allocation de la liste des tâches");
        agni_task_t** old_tasks = agni_tasks;
        uint64_t old_tasks_len = agni_tasks_map_len;
        if (old_tasks) {
            memcpy(grown, old_tasks, (size_t)agni_tasks_len * sizeof(agni_task_t*));
        }
        agni_tasks = grown;
        agni_tasks_map_len = agni_round_up_page((uint64_t)new_cap * sizeof(agni_task_t*));
        agni_tasks_cap = new_cap;
        if (old_tasks) {
            agni_mmap_release(old_tasks, old_tasks_len);
        }
    }
    agni_task_t* t = (agni_task_t*)agni_mmap_zero(
        sizeof(agni_task_t), "Échec d'allocation de coroutine / tâche");
    t->map_len = agni_round_up_page(sizeof(agni_task_t));
    t->result_buf = agni_mmap_zero(
        (uint64_t)result_size, "Échec d'allocation du résultat de tâche");
    t->result_map_len = agni_round_up_page((uint64_t)result_size);
    t->result_size = result_size;
    t->owner = pthread_self();
    t->fn = fn;
    t->arg = arg;
    t->joined = 0;
    if (pthread_create(&t->thread, NULL, agni_task_worker, t) != 0) {
        agni_mmap_release(t->result_buf, t->result_map_len);
        agni_mmap_release(t, t->map_len);
        agni_panic("Impossible de créer le thread de la coroutine");
    }
    agni_tasks[agni_tasks_len++] = t;
    return t;
}

// प्रतीक्षस्व (pratikshasva / await) : joint si nécessaire et recopie le
// résultat plat dans `out`. Ne libère PAS la tâche (libérée par
// agni_task_join_from) : un deuxième await renvoie le même résultat.
void agni_task_await_into(agni_task_t* task, void* out) {
    if (!task) {
        agni_panic("प्रतीक्षस्व (await) sur une tâche nulle (Null pointer)");
    }
    if (!pthread_equal(task->owner, pthread_self())) {
        agni_panic("प्रतीक्षस्व (await) depuis un thread qui n'a pas lancé la tâche");
    }
    if (!task->result_buf) {
        agni_panic("Tampon de résultat de tâche absent");
    }
    agni_task_join_once(task);
    if (out) {
        memcpy(out, task->result_buf, (size_t)task->result_size);
    }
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
        agni_mmap_release(agni_tasks[i]->result_buf, agni_tasks[i]->result_map_len);
        agni_mmap_release(agni_tasks[i], agni_tasks[i]->map_len);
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

// File typée générique (P2 vague 29) : tampon circulaire d'octets,
// mêmes sémantiques mutex/conditions que le canal i64 ci-dessus.
typedef struct {
    uint8_t* buffer;
    int64_t capacity;
    int64_t elem_size;
    int64_t head;
    int64_t tail;
    int64_t count;
    int closed;
    pthread_mutex_t mutex;
    pthread_cond_t not_empty;
    pthread_cond_t not_full;
} agni_tqueue_t;

static agni_tqueue_t* agni_tqueue_check(void* q, const char* what) {
    if (!q) {
        agni_panic(what);
    }
    return (agni_tqueue_t*)q;
}

void* agni_tqueue_new(int64_t cap, int64_t elem_size) {
    if (cap <= 0) {
        agni_panic("queue_new : capacité invalide (doit être > 0)");
    }
    if (elem_size < 0) {
        agni_panic("queue_new : taille d'élément invalide");
    }
    uint64_t esz = elem_size == 0 ? 1 : (uint64_t)elem_size;
    if ((uint64_t)cap > SIZE_MAX / esz) {
        agni_panic("queue_new : taille de tampon hors limites");
    }
    // Structure et tampon dans un seul mmap. Limite connue : un canal ou une
    // file n'est jamais rendu au système — `close` ne pose qu'un drapeau,
    // car un lecteur peut encore vider la file après la fermeture et qu'aucun
    // décompte de références ne dit quand le dernier utilisateur a fini. Un
    // programme qui en crée à tour de bras (un par connexion…) accumule au
    // moins une page par canal ; le retrait sûr demande une règle de
    // possession côté compilateur (voir TODO.md).
    uint64_t buf_off =
        (sizeof(agni_tqueue_t) + 15ULL) & ~15ULL;
    if ((uint64_t)cap * esz > UINT64_MAX - buf_off) {
        agni_panic("queue_new : taille de tampon hors limites");
    }
    agni_tqueue_t* q = (agni_tqueue_t*)agni_mmap_zero(
        buf_off + (uint64_t)cap * esz, "queue_new : mémoire insuffisante");
    q->buffer = (uint8_t*)q + buf_off;
    q->capacity = cap;
    q->elem_size = (int64_t)esz;
    q->head = 0;
    q->tail = 0;
    q->count = 0;
    q->closed = 0;
    if (pthread_mutex_init(&q->mutex, NULL) != 0
        || pthread_cond_init(&q->not_empty, NULL) != 0
        || pthread_cond_init(&q->not_full, NULL) != 0) {
        agni_panic("Échec d'initialisation des primitives de synchronisation de la file (queue_new)");
    }
    return q;
}

void agni_tqueue_send(void* qptr, const void* val) {
    agni_tqueue_t* q = agni_tqueue_check(qptr, "queue_send sur une file nulle (Null pointer)");
    pthread_mutex_lock(&q->mutex);
    while (q->count == q->capacity && !q->closed) {
        pthread_cond_wait(&q->not_full, &q->mutex);
    }
    if (q->closed) {
        pthread_mutex_unlock(&q->mutex);
        agni_panic("Envoi sur une file fermée (queue_send)");
    }
    memcpy(q->buffer + (size_t)q->tail * (size_t)q->elem_size, val, (size_t)q->elem_size);
    q->tail = (q->tail + 1) % q->capacity;
    q->count++;
    pthread_cond_signal(&q->not_empty);
    pthread_mutex_unlock(&q->mutex);
}

int64_t agni_tqueue_recv(void* qptr, void* out) {
    agni_tqueue_t* q = agni_tqueue_check(qptr, "queue_recv sur une file nulle (Null pointer)");
    pthread_mutex_lock(&q->mutex);
    while (q->count == 0 && !q->closed) {
        pthread_cond_wait(&q->not_empty, &q->mutex);
    }
    if (q->count == 0 && q->closed) {
        pthread_mutex_unlock(&q->mutex);
        return 0;
    }
    memcpy(out, q->buffer + (size_t)q->head * (size_t)q->elem_size, (size_t)q->elem_size);
    q->head = (q->head + 1) % q->capacity;
    q->count--;
    pthread_cond_signal(&q->not_full);
    pthread_mutex_unlock(&q->mutex);
    return 1;
}

int64_t agni_tqueue_try_recv(void* qptr, void* out) {
    agni_tqueue_t* q = agni_tqueue_check(qptr, "queue_try_recv sur une file nulle (Null pointer)");
    pthread_mutex_lock(&q->mutex);
    if (q->count == 0) {
        pthread_mutex_unlock(&q->mutex);
        return 0;
    }
    memcpy(out, q->buffer + (size_t)q->head * (size_t)q->elem_size, (size_t)q->elem_size);
    q->head = (q->head + 1) % q->capacity;
    q->count--;
    pthread_cond_signal(&q->not_full);
    pthread_mutex_unlock(&q->mutex);
    return 1;
}

void agni_tqueue_close(void* qptr) {
    agni_tqueue_t* q = agni_tqueue_check(qptr, "queue_close sur une file nulle (Null pointer)");
    pthread_mutex_lock(&q->mutex);
    q->closed = 1;
    pthread_cond_broadcast(&q->not_empty);
    pthread_cond_broadcast(&q->not_full);
    pthread_mutex_unlock(&q->mutex);
}

int64_t agni_tqueue_len(void* qptr) {
    agni_tqueue_t* q = agni_tqueue_check(qptr, "queue_len sur une file nulle (Null pointer)");
    pthread_mutex_lock(&q->mutex);
    int64_t n = q->count;
    pthread_mutex_unlock(&q->mutex);
    return n;
}

int64_t agni_tqueue_capacity(void* qptr) {
    agni_tqueue_t* q = agni_tqueue_check(qptr, "queue_capacity sur une file nulle (Null pointer)");
    return q->capacity;
}

agni_nadi_t* agni_nadi_new(int64_t cap) {
    if (cap <= 0) cap = 1;
    if ((uint64_t)cap > SIZE_MAX / sizeof(int64_t)) {
        agni_panic("Capacité de canal (नाडी) trop grande");
    }
    // Structure et tampon dans un seul mmap (même limite que les files
    // typées : jamais rendu explicitement, voir agni_tqueue_new).
    uint64_t buf_off = (sizeof(agni_nadi_t) + 15ULL) & ~15ULL;
    if ((uint64_t)cap * sizeof(int64_t) > UINT64_MAX - buf_off) {
        agni_panic("Capacité de canal (नाडी) trop grande");
    }
    agni_nadi_t* ch = (agni_nadi_t*)agni_mmap_zero(
        buf_off + (uint64_t)cap * sizeof(int64_t),
        "Échec d'allocation du canal (नाडी)");
    ch->buffer = (int64_t*)((char*)ch + buf_off);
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

// --- Module os (P2 vague 20) : environnement, répertoires, binaire ---
// getenv -> chaîne Agni (vide si absente).
int64_t* agni_env_get(const char* name) {
    const char* v = getenv(name ? name : "");
    return agni_cstr_to_shreni(v ? v : "");
}

int64_t agni_os_is_dir(const char* path) {
    struct stat st;
    return (path && stat(path, &st) == 0 && S_ISDIR(st.st_mode)) ? 1 : 0;
}

int64_t agni_os_is_file(const char* path) {
    struct stat st;
    return (path && stat(path, &st) == 0 && S_ISREG(st.st_mode)) ? 1 : 0;
}

// Noms d'un répertoire (hors "." et "..") ; tableau vide si erreur.
// Deux passes sur le même handle (comptage puis remplissage) : le tableau
// final est alloué une fois à sa taille exacte, aucune recopie de la Data
// Stack quand les noms croissent après lui.
int64_t* agni_os_read_dir(const char* path) {
    if (!path) return agni_array_new(0, sizeof(int64_t));
    DIR* d = opendir(path);
    if (!d) return agni_array_new(0, sizeof(int64_t));
    struct dirent* ent;
    int64_t count = 0;
    while ((ent = readdir(d)) != NULL) {
        if (strcmp(ent->d_name, ".") != 0 && strcmp(ent->d_name, "..") != 0) {
            count++;
        }
    }
    int64_t* arr = agni_array_new(count, sizeof(int64_t));
    rewinddir(d);
    int64_t* slot = (int64_t*)((char*)arr + 8);
    int64_t i = 0;
    while ((ent = readdir(d)) != NULL && i < count) {
        if (strcmp(ent->d_name, ".") == 0 || strcmp(ent->d_name, "..") == 0) {
            continue;
        }
        int64_t* name = agni_cstr_to_shreni(ent->d_name);
        slot[i++] = (int64_t)(intptr_t)name;
    }
    closedir(d);
    arr[0] = i;
    return arr;
}

// Lecture binaire complète (octets NUL compris) ; vide si erreur.
int64_t* agni_os_read_bytes(const char* path) {
    if (!path) return agni_bytes_wrap((const uint8_t*)"", 0, 1);
    FILE* f = fopen(path, "rb");
    if (!f) return agni_bytes_wrap((const uint8_t*)"", 0, 1);
    if (fseek(f, 0, SEEK_END) != 0) {
        fclose(f);
        return agni_bytes_wrap((const uint8_t*)"", 0, 1);
    }
    long sz = ftell(f);
    if (sz < 0 || fseek(f, 0, SEEK_SET) != 0) {
        fclose(f);
        return agni_bytes_wrap((const uint8_t*)"", 0, 1);
    }
    uint8_t* buf = (uint8_t*)agni_stack_alloc((uint64_t)sz + 1);
    size_t got = fread(buf, 1, (size_t)sz, f);
    fclose(f);
    return agni_bytes_wrap(buf, (int64_t)got, 1);
}

// Sous-processus (P3) : fork/execvp + attente ; renvoie le code de sortie,
// 128+signal si tué, -1 si l'exécution n'a pas pu démarrer. `args` est une
// श्रेणी[vakyam] ([len][pointeurs…]) ; chaque élément est copié en chaîne C.
extern char** environ;

/* Chemin à lancer pour `path` : tel quel s'il contient '/' ; sinon le
 * premier `<élément du PATH>/path` exécutable. À défaut, `path` lui-même :
 * l'`execve` de l'enfant rendra l'erreur (ENOENT), que le parent relit.
 * Écrit au plus `cap` octets dans `out`. */
static void agni_find_in_path(const char* path, const char* search, char* out, uint64_t cap) {
    size_t plen = strlen(path);
    if (cap == 0) return;
    out[0] = '\0';
    if (plen + 1 > cap) return;
    memcpy(out, path, plen + 1);
    if (strchr(path, '/') || !search) return;
    const char* p = search;
    while (*p) {
        const char* end = strchr(p, ':');
        size_t dlen = end ? (size_t)(end - p) : strlen(p);
        /* Un élément vide du PATH désigne le répertoire courant. */
        if (dlen == 0 && access(path, X_OK) == 0) {
            memcpy(out, path, plen + 1);
            return;
        }
        if (dlen > 0 && dlen + 1 + plen + 1 <= cap) {
            memcpy(out, p, dlen);
            out[dlen] = '/';
            memcpy(out + dlen + 1, path, plen + 1);
            if (access(out, X_OK) == 0) return;
        }
        if (!end) break;
        p = end + 1;
    }
    /* Introuvable : le nom seul, l'exec rendra ENOENT. */
    memcpy(out, path, plen + 1);
}

int64_t agni_os_spawn(const char* path, int64_t* args) {
    if (!path || !args) return -1;
    int64_t n = args[0];
    if (n < 0) return -1;
    // Taille du `argv` (pointeurs) : un décompte déraisonnable est refusé
    // avant la multiplication, qui déborderait.
    if ((uint64_t)n > (UINT64_MAX / sizeof(char*)) - 2) return -1;
    uint64_t saved = agni_stack_save();
    char** argv = (char**)agni_stack_alloc((uint64_t)(n + 2) * sizeof(char*));
    argv[0] = (char*)path;
    const int64_t* elems = (const int64_t*)((const char*)args + 8);
    for (int64_t i = 0; i < n; i++) {
        const int64_t* elem = (const int64_t*)(intptr_t)elems[i];
        if (!elem) {
            argv[i + 1] = (char*)"";
            continue;
        }
        int64_t len = elem[0];
        if (len < 0) len = 0;
        char* copy = (char*)agni_stack_alloc((uint64_t)len + 1);
        memcpy(copy, (const char*)elem + 8, (size_t)len);
        copy[len] = '\0';
        argv[i + 1] = copy;
    }
    argv[n + 1] = NULL;
    // Canal d'erreur d'exec : l'extrémité d'écriture est close-on-exec.
    // Un execvp réussi la ferme silencieusement (lecture = EOF) ; un
    // échec y écrit errno AVANT le _exit(127) de l'enfant — sinon le
    // parent ne peut pas distinguer « programme introuvable » (-1,
    // jamais démarré) d'un programme qui sort vraiment avec 127.
    int pipefd[2];
    if (pipe(pipefd) < 0) {
        agni_stack_restore(saved);
        return -1;
    }
    int fl = fcntl(pipefd[1], F_GETFD);
    if (fl < 0 || fcntl(pipefd[1], F_SETFD, fl | FD_CLOEXEC) < 0) {
        close(pipefd[0]);
        close(pipefd[1]);
        agni_stack_restore(saved);
        return -1;
    }
    // L'exécutable est cherché dans le PATH ICI, dans le parent : entre
    // `fork` et `exec`, l'enfant d'un processus multithreadé n'a le droit
    // d'appeler que des fonctions sûres vis-à-vis des signaux. `execvp`
    // ne l'est pas (il lit l'environnement et alloue) : un autre thread
    // tenant le verrou de l'allocateur au moment du `fork` figeait l'enfant
    // sur un exec qui ne vient jamais. `execve`, `close`, `write` et
    // `_exit` le sont.
    const char* search = getenv("PATH");
    uint64_t cap = (uint64_t)strlen(path) + (search ? strlen(search) : 0) + 2;
    char* resolved = (char*)agni_stack_alloc(cap);
    agni_find_in_path(path, search, resolved, cap);
    pid_t pid = fork();
    if (pid < 0) {
        close(pipefd[0]);
        close(pipefd[1]);
        agni_stack_restore(saved);
        return -1;
    }
    if (pid == 0) {
        close(pipefd[0]);
        execve(resolved, argv, environ);
        int e = errno;
        ssize_t ignored = write(pipefd[1], &e, sizeof(e));
        (void)ignored;
        _exit(127);
    }
    close(pipefd[1]);
    int child_errno = 0;
    ssize_t got;
    // Un signal au moment de la lecture ne doit pas reclasser l'échec.
    do {
        got = read(pipefd[0], &child_errno, sizeof(child_errno));
    } while (got < 0 && errno == EINTR);
    close(pipefd[0]);
    int status = 0;
    pid_t w;
    do {
        w = waitpid(pid, &status, 0);
    } while (w < 0 && errno == EINTR);
    agni_stack_restore(saved);
    if (w < 0) return -1;
    if (got == (ssize_t)sizeof(child_errno)) return -1;
    if (WIFEXITED(status)) return WEXITSTATUS(status);
    if (WIFSIGNALED(status)) return 128 + WTERMSIG(status);
    return -1;
}

// Écriture binaire par longueur explicite ; 1 si tout est écrit.
int64_t agni_os_write_bytes(const char* path, const uint8_t* data, int64_t len) {
    if (!path || len < 0 || (len > 0 && !data)) return 0;
    FILE* f = fopen(path, "wb");
    if (!f) return 0;
    size_t put = len > 0 ? fwrite(data, 1, (size_t)len, f) : 0;
    fclose(f);
    return ((int64_t)put == len) ? 1 : 0;
}

const char* agni_os_platform(void) {
#if defined(_WIN32)
    return "windows";
#elif defined(__APPLE__)
    return "macos";
#else
    return "linux";
#endif
}

// पठ_पङ्क्ति (patha_pankti / read_line) : lit une ligne ENTIÈRE de stdin
// (sans limite de longueur), sans le '\n' / '\r\n' final. Chaîne vide en fin
// de fichier. Le résultat est copié sur la pile de données ; la ligne est
// lue dans un tampon mmap thread-local réutilisé (aucun malloc/getline).
char* agni_patha_pankti(void) {
    uint64_t len = 0;
    int c;
    while ((c = fgetc(stdin)) != EOF) {
        if (c == '\n') {
            break;
        }
        if (len + 1 > agni_line_cap) {
            uint64_t new_cap = agni_line_cap ? agni_line_cap : 8192;
            while (new_cap < len + 2) {
                if (new_cap > UINT64_MAX / 2) {
                    agni_panic("पठ_पङ्क्ति (patha_pankti) : mémoire insuffisante pour lire la ligne");
                }
                new_cap *= 2;
            }
            char* grown = (char*)agni_mmap_zero(
                new_cap,
                "पठ_पङ्क्ति (patha_pankti) : mémoire insuffisante pour lire la ligne");
            if (agni_line_buf) {
                memcpy(grown, agni_line_buf, (size_t)len);
                agni_mmap_release(agni_line_buf, agni_line_cap);
            }
            agni_line_buf = grown;
            agni_line_cap = agni_round_up_page(new_cap);
        }
        agni_line_buf[len++] = (char)c;
    }
    if (len == 0) {
        return "";
    }
    if (agni_line_buf[len - 1] == '\r') {
        len--;
    }
    char* buf = (char*)agni_stack_alloc(len + 1);
    memcpy(buf, agni_line_buf, (size_t)len);
    buf[len] = '\0';
    return buf;
}

/* Normalisation Unicode à l'exécution (NFD/NFC, renormalisation des
 * chaînes) : tables générées dans unicode_decomp.h. Les octets invalides
 * UTF-8 sont conservés tels quels (sentinelle >= 0x110000). */
#include "unicode_decomp.h"

#define AGNI_CP_INVALID(cp) ((cp) >= 0x110000u)

static uint8_t agni_ccc_of(uint32_t cp) {
    size_t lo = 0, hi = sizeof(agni_ccc_table) / sizeof(agni_ccc_table[0]);
    while (lo < hi) {
        size_t mid = lo + (hi - lo) / 2;
        if (agni_ccc_table[mid].cp < cp) lo = mid + 1;
        else if (agni_ccc_table[mid].cp > cp) hi = mid;
        else return agni_ccc_table[mid].ccc;
    }
    return 0;
}

static const AgniDecompEntry* agni_find_decomp(uint32_t cp) {
    size_t lo = 0, hi = sizeof(agni_decompositions) / sizeof(agni_decompositions[0]);
    while (lo < hi) {
        size_t mid = lo + (hi - lo) / 2;
        if (agni_decompositions[mid].cp < cp) lo = mid + 1;
        else if (agni_decompositions[mid].cp > cp) hi = mid;
        else return &agni_decompositions[mid];
    }
    return NULL;
}

static int64_t agni_find_singleton(uint32_t cp) {
    size_t lo = 0, hi = sizeof(agni_singleton_src) / sizeof(agni_singleton_src[0]);
    while (lo < hi) {
        size_t mid = lo + (hi - lo) / 2;
        if (agni_singleton_src[mid] < cp) lo = mid + 1;
        else if (agni_singleton_src[mid] > cp) hi = mid;
        else return (int64_t)agni_singleton_dst[mid];
    }
    return -1;
}

static int64_t agni_find_compose(uint32_t a, uint32_t b) {
    size_t lo = 0, hi = sizeof(agni_compositions) / sizeof(agni_compositions[0]);
    while (lo < hi) {
        size_t mid = lo + (hi - lo) / 2;
        const AgniComposeEntry* e = &agni_compositions[mid];
        if (e->a < a || (e->a == a && e->b < b)) lo = mid + 1;
        else if (e->a > a || (e->a == a && e->b > b)) hi = mid;
        else return (int64_t)e->result;
    }
    return -1;
}

static uint32_t agni_hangul_compose(uint32_t a, uint32_t b) {
    if (a >= 0x1100 && a <= 0x1112 && b >= 0x1161 && b <= 0x1175) {
        return 0xAC00u + ((a - 0x1100u) * 21u + (b - 0x1161u)) * 28u;
    }
    if (a >= 0xAC00u && a <= 0xD7A3u && (a - 0xAC00u) % 28u == 0 && b >= 0x11A8u && b <= 0x11C2u) {
        return a + (b - 0x11A7u);
    }
    return 0;
}

/* Décode un point de code UTF-8 ; octet invalide -> sentinelle, 1 octet consommé. */
static uint32_t agni_utf8_decode(const unsigned char* s, int64_t len, int64_t pos, int64_t* used) {
    unsigned char b0 = s[pos];
    if (b0 < 0x80u) { *used = 1; return b0; }
    int need = (b0 >= 0xC2u && b0 <= 0xDFu) ? 2
             : (b0 >= 0xE0u && b0 <= 0xEFu) ? 3
             : (b0 >= 0xF0u && b0 <= 0xF4u) ? 4 : 0;
    if (need == 0 || pos + need > len) { *used = 1; return 0x110000u + b0; }
    uint32_t cp = (need == 2) ? (uint32_t)(b0 & 0x1Fu)
                : (need == 3) ? (uint32_t)(b0 & 0x0Fu)
                              : (uint32_t)(b0 & 0x07u);
    for (int i = 1; i < need; i++) {
        unsigned char bx = s[pos + i];
        if (bx < 0x80u || bx > 0xBFu) { *used = 1; return 0x110000u + b0; }
        cp = (cp << 6) | (uint32_t)(bx & 0x3Fu);
    }
    uint32_t min_cp = (need == 2) ? 0x80u : (need == 3) ? 0x800u : 0x10000u;
    if (cp < min_cp || cp > 0x10FFFFu || (cp >= 0xD800u && cp <= 0xDFFFu)) {
        *used = 1;
        return 0x110000u + b0;
    }
    *used = need;
    return cp;
}

static int64_t agni_utf8_encode(uint32_t cp, unsigned char* out) {
    if (AGNI_CP_INVALID(cp)) {
        out[0] = (unsigned char)(cp - 0x110000u);
        return 1;
    }
    if (cp < 0x80u) { out[0] = (unsigned char)cp; return 1; }
    if (cp < 0x800u) {
        out[0] = (unsigned char)(0xC0u | (cp >> 6));
        out[1] = (unsigned char)(0x80u | (cp & 0x3Fu));
        return 2;
    }
    if (cp < 0x10000u) {
        out[0] = (unsigned char)(0xE0u | (cp >> 12));
        out[1] = (unsigned char)(0x80u | ((cp >> 6) & 0x3Fu));
        out[2] = (unsigned char)(0x80u | (cp & 0x3Fu));
        return 3;
    }
    out[0] = (unsigned char)(0xF0u | (cp >> 18));
    out[1] = (unsigned char)(0x80u | ((cp >> 12) & 0x3Fu));
    out[2] = (unsigned char)(0x80u | ((cp >> 6) & 0x3Fu));
    out[3] = (unsigned char)(0x80u | (cp & 0x3Fu));
    return 4;
}

static char* agni_unicode_normalize_impl(const char* s, int64_t len, int64_t* out_len, int compose) {
    if (!s || len < 0) len = 0;
    const unsigned char* bytes = (const unsigned char*)s;
    /* Chaque point de code s'étend en au plus 4 points de code décomposés. */
    uint64_t cap_cps = (uint64_t)(len > 0 ? len : 1) * 4u + 16u;
    uint32_t* buf_a = (uint32_t*)agni_mmap_zero(cap_cps * sizeof(uint32_t), "unicode: tampons");
    uint32_t* buf_b = (uint32_t*)agni_mmap_zero(cap_cps * sizeof(uint32_t), "unicode: tampons");
    uint32_t* cps = buf_a;
    uint32_t* nxt = buf_b;
    int64_t n = 0;
    for (int64_t i = 0; i < len;) {
        int64_t used = 1;
        cps[n++] = agni_utf8_decode(bytes, len, i, &used);
        i += used;
    }
    /* Repli des ligatures latines (ﬁ -> fi…), comme le lexer Rust : même
     * jeton que la séquence. NFC seulement — la ligature est une
     * décomposition de compatibilité, hors NFD. Sans lui, le lexer
     * auto-hébergé (qui normalise par ici) divergeait du lexer Rust sur
     * un littéral contenant une ligature. */
    if (compose) {
        int64_t w = 0;
        for (int64_t i = 0; i < n; i++) {
            uint32_t cp = cps[i];
            const char* rep = cp == 0xFB00u ? "ff"
                            : cp == 0xFB01u ? "fi"
                            : cp == 0xFB02u ? "fl"
                            : cp == 0xFB03u ? "ffi"
                            : cp == 0xFB04u ? "ffl"
                            : (cp == 0xFB05u || cp == 0xFB06u) ? "st" : NULL;
            if (rep) {
                for (const char* q = rep; *q; q++) nxt[w++] = (uint32_t)(unsigned char)*q;
            } else {
                nxt[w++] = cp;
            }
        }
        n = w;
        uint32_t* swap_tmp = cps;
        cps = nxt;
        nxt = swap_tmp;
    }
    /* Singletons canoniques d'abord, dans les deux formes : NFD doit aussi
     * les décomposer (sinon Å, Ω, K… restent inchangés en NFD). */
    {
        int64_t guard = 0;
        int changed = 1;
        while (changed && guard++ < 64) {
            changed = 0;
            for (int64_t i = 0; i < n; i++) {
                int64_t to = agni_find_singleton(cps[i]);
                if (to >= 0 && (uint32_t)to != cps[i]) { cps[i] = (uint32_t)to; changed = 1; }
            }
        }
    }
    /* Expansion canonique jusqu'au point fixe (tables + hangul), ping-pong. */
    {
        int64_t guard = 0;
        int changed = 1;
        while (changed && guard++ < 64) {
            changed = 0;
            int64_t w = 0;
            for (int64_t i = 0; i < n; i++) {
                uint32_t cp = cps[i];
                if (cp >= 0xAC00u && cp <= 0xD7A3u) {
                    uint32_t sidx = cp - 0xAC00u;
                    nxt[w++] = 0x1100u + sidx / 588u;
                    nxt[w++] = 0x1161u + (sidx % 588u) / 28u;
                    if (sidx % 28u) nxt[w++] = 0x11A7u + sidx % 28u;
                    changed = 1;
                } else if (!AGNI_CP_INVALID(cp)) {
                    const AgniDecompEntry* e = agni_find_decomp(cp);
                    if (e) {
                        for (uint8_t j = 0; j < e->len; j++) nxt[w++] = e->seq[j];
                        changed = 1;
                    } else {
                        nxt[w++] = cp;
                    }
                } else {
                    nxt[w++] = cp;
                }
            }
            n = w;
            uint32_t* swap_tmp = cps;
            cps = nxt;
            nxt = swap_tmp;
        }
    }
    /* Réordonnancement canonique : chaque suite de marques combinantes
     * (classe non nulle) qui suit un starter est triée par classe, de façon
     * stable (UAX #15). Tri par suite — et non à bulles sur tout le texte,
     * quadratique sur une longue suite de marques : le lexer auto-hébergé
     * normalise un fichier entier. Insertion pour les suites courantes,
     * comptage stable (256 classes) au-delà de 32 marques : jamais
     * quadratique. Même résultat que le tri à bulles d'avant. */
    {
        int64_t i = 0;
        while (i < n) {
            if (agni_ccc_of(cps[i]) == 0) { i++; continue; }
            int64_t start = i;
            while (i < n && agni_ccc_of(cps[i]) != 0) i++;
            int64_t run = i - start;
            if (run <= 1) continue;
            if (run <= 32) {
                for (int64_t a = start + 1; a < i; a++) {
                    uint32_t cp = cps[a];
                    uint8_t cc = agni_ccc_of(cp);
                    int64_t b = a - 1;
                    while (b >= start && agni_ccc_of(cps[b]) > cc) {
                        cps[b + 1] = cps[b];
                        b--;
                    }
                    cps[b + 1] = cp;
                }
            } else {
                uint32_t counts[256];
                uint32_t offsets[256];
                memset(counts, 0, sizeof(counts));
                for (int64_t k = start; k < i; k++) counts[agni_ccc_of(cps[k])]++;
                uint32_t running = 0;
                for (int c = 0; c < 256; c++) {
                    offsets[c] = running;
                    running += counts[c];
                }
                for (int64_t k = start; k < i; k++) {
                    nxt[start + offsets[agni_ccc_of(cps[k])]++] = cps[k];
                }
                memcpy(cps + start, nxt + start, (size_t)run * sizeof(uint32_t));
            }
        }
    }
    if (compose) {
        /* Composition primaire avec blocage (miroir du lexer Rust), dans l'autre tampon. */
        uint32_t* out = nxt;
        int64_t m = 0;
        int64_t last_starter = -1;
        uint8_t last_ccc = 0;
        for (int64_t i = 0; i < n; i++) {
            uint32_t ch = cps[i];
            uint8_t ccc = agni_ccc_of(ch);
            int composed = 0;
            if (last_starter >= 0 && (last_ccc == 0 || last_ccc < ccc)) {
                uint32_t comp = agni_hangul_compose(out[last_starter], ch);
                if (!comp) {
                    int64_t r = agni_find_compose(out[last_starter], ch);
                    if (r >= 0) comp = (uint32_t)r;
                }
                if (comp) { out[last_starter] = comp; composed = 1; }
            }
            if (!composed) {
                out[m] = ch;
                if (ccc == 0) last_starter = m;
                m++;
                last_ccc = ccc;
            }
        }
        n = m;
        uint32_t* swap_tmp = cps;
        cps = out;
        nxt = swap_tmp;
    }
    uint64_t cap_out = (uint64_t)(len > 0 ? len : 1) * 8u + 64u;
    unsigned char* tmp = (unsigned char*)agni_mmap_zero(cap_out, "unicode: tampons");
    int64_t olen = 0;
    for (int64_t i = 0; i < n; i++) {
        olen += agni_utf8_encode(cps[i], tmp + olen);
    }
    agni_mmap_release(buf_a, cap_cps * sizeof(uint32_t));
    agni_mmap_release(buf_b, cap_cps * sizeof(uint32_t));
    char* res = (char*)agni_stack_alloc((uint64_t)olen + 1u);
    memcpy(res, tmp, (size_t)olen);
    res[olen] = '\0';
    agni_mmap_release(tmp, cap_out);
    if (out_len) *out_len = olen;
    return res;
}
char* agni_unicode_nfd(const char* s, int64_t len, int64_t* out_len) {
    return agni_unicode_normalize_impl(s, len, out_len, 0);
}

char* agni_unicode_nfc(const char* s, int64_t len, int64_t* out_len) {
    return agni_unicode_normalize_impl(s, len, out_len, 1);
}

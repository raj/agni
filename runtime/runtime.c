#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
#include <errno.h>
#include <sys/mman.h>
#include <pthread.h>
#include <unistd.h>
#include <math.h>
#include <sys/time.h>
#include <sched.h>

// Pile de données de 64 Mo isolée par thread (style Goose Data Stack)
#define AGNI_STACK_DEFAULT_CAP (64 * 1024 * 1024)

static __thread char* agni_data_stack = NULL;
static __thread uint64_t agni_data_stack_top = 0;
static __thread uint64_t agni_data_stack_cap = 0;

// Pile fantôme des marques de scope (क्षेत्र) actives.
// Nécessaire au push dynamique (योजय) : une श्रेणी ne peut être étendue que si
// aucune marque de scope active ne risquerait de tronquer sa croissance au rollback.
#define AGNI_MAX_SCOPE_MARKS 1024
static __thread uint64_t agni_scope_marks[AGNI_MAX_SCOPE_MARKS];
static __thread int agni_scope_depth = 0;

void agni_panic(const char* msg) {
    fprintf(stderr, "\n🔥 [अग्नि-प्रमाद / Agni Panic] : %s\n", msg);
    exit(1);
}

void agni_init(void) {
    if (agni_data_stack != NULL) {
        return;
    }
    agni_data_stack_cap = AGNI_STACK_DEFAULT_CAP;
    agni_data_stack = (char*)mmap(
        NULL,
        agni_data_stack_cap,
        PROT_READ | PROT_WRITE,
        MAP_PRIVATE | MAP_ANONYMOUS,
        -1,
        0
    );
    if (agni_data_stack == MAP_FAILED) {
        // Repli sur malloc en cas d'échec mmap
        agni_data_stack = (char*)malloc(agni_data_stack_cap);
        if (!agni_data_stack) {
            agni_panic("Impossible d'allouer la pile de données Agni (Data Stack)");
        }
    }
    agni_data_stack_top = 0;
}

uint64_t agni_stack_save(void) {
    if (agni_data_stack == NULL) {
        agni_init();
    }
    if (agni_scope_depth < AGNI_MAX_SCOPE_MARKS) {
        agni_scope_marks[agni_scope_depth++] = agni_data_stack_top;
    }
    return agni_data_stack_top;
}

void agni_stack_restore(uint64_t mark) {
    if (mark <= agni_data_stack_cap) {
        agni_data_stack_top = mark;
        // Dépile toutes les marques de scopes désormais terminées
        while (agni_scope_depth > 0 && agni_scope_marks[agni_scope_depth - 1] >= mark) {
            agni_scope_depth--;
        }
    }
}

void* agni_stack_alloc(uint64_t bytes) {
    if (agni_data_stack == NULL) {
        agni_init();
    }
    // Alignement strict sur 8 octets
    uint64_t aligned_bytes = (bytes + 7) & ~((uint64_t)7);
    if (agni_data_stack_top + aligned_bytes > agni_data_stack_cap) {
        agni_panic("Dépassement de capacité de la pile de données (Data Stack Overflow)");
    }
    void* ptr = (void*)(agni_data_stack + agni_data_stack_top);
    agni_data_stack_top += aligned_bytes;
    return ptr;
}

uint64_t agni_stack_used(void) {
    return agni_data_stack_top;
}

// Profondeur courante de la pile fantôme de marques (pour la promotion au retour)
int64_t agni_mark_depth(void) {
    return (int64_t)agni_scope_depth;
}

void agni_truncate_marks(int64_t depth) {
    if (depth >= 0 && (uint64_t)depth <= agni_scope_depth) {
        agni_scope_depth = (uint64_t)depth;
    }
}

void agni_bounds_check(int64_t index, int64_t len) {
    if (index < 0 || index >= len) {
        char err[128];
        snprintf(err, sizeof(err), "Index hors limites : index %ld pour une taille de %ld", (long)index, (long)len);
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
    int len = snprintf(buf, sizeof(buf), "%ld", (long)n);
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

// Alloue un tableau d'entiers i64 sur la pile de données
// Structure mémoire plate : [taille (8 octets)] [élément 0] [élément 1] ...
int64_t* agni_array_new(int64_t len) {
    if (len < 0) {
        agni_panic("Taille de tableau négative interdite");
    }
    int64_t* arr = (int64_t*)agni_stack_alloc((len + 1) * sizeof(int64_t));
    arr[0] = len;
    for (int64_t i = 1; i <= len; i++) {
        arr[i] = 0;
    }
    return arr;
}

int64_t agni_array_len(int64_t* arr) {
    if (!arr) return 0;
    return arr[0];
}

int64_t agni_array_get(int64_t* arr, int64_t idx) {
    if (!arr) {
        agni_panic("Tentative d'accès à un tableau nul (Null pointer)");
    }
    agni_bounds_check(idx, arr[0]);
    return arr[1 + idx];
}

void agni_array_set(int64_t* arr, int64_t idx, int64_t val) {
    if (!arr) {
        agni_panic("Tentative d'écriture dans un tableau nul (Null pointer)");
    }
    agni_bounds_check(idx, arr[0]);
    arr[1 + idx] = val;
}

// Ajoute dynamiquement un élément à la fin d'une श्रेणी (योजय / yojaya / push).
// Stratégie d'arène :
//   - si le tableau est au sommet de la pile de données et qu'aucun scope (क्षेत्र)
//     actif ne tronquerait sa croissance : extension en place par pointer bump (O(1)) ;
//   - sinon : recopie dans un tableau plus grand (l'ancien sera recyclé au rollback) ;
//   - si le tableau précède une marque de scope active : panique explicite, car
//     l'extension serait libérée par le rollback du क्षेत्र tandis que la variable survit.
int64_t* agni_array_push(int64_t* arr, int64_t val) {
    if (!arr) {
        agni_panic("Tentative d'ajout (योजय / push) dans un tableau nul (Null pointer)");
    }
    int64_t len = arr[0];
    uint64_t arr_bytes = (uint64_t)(len + 1) * sizeof(int64_t);
    char* arr_start = (char*)arr;

    if (agni_data_stack != NULL
        && arr_start >= agni_data_stack
        && arr_start < agni_data_stack + agni_data_stack_cap) {
        uint64_t arr_end_off = (uint64_t)(arr_start - agni_data_stack) + arr_bytes;
        // Marque de scope la plus profonde encore active
        uint64_t floor_off = (agni_scope_depth > 0)
            ? agni_scope_marks[agni_scope_depth - 1]
            : 0;
        if (floor_off >= arr_end_off) {
            agni_panic("योजय (push) interdit : la श्रेणी précède le क्षेत्र (scope) actif ; "
                       "déclarez le tableau à l'intérieur du क्षेत्र pour pouvoir l'étendre");
        }
        if (arr_end_off == agni_data_stack_top) {
            // Extension en place : simple pointer bump d'un cran
            agni_stack_alloc(sizeof(int64_t));
            arr[0] = len + 1;
            arr[1 + len] = val;
            return arr;
        }
    }

    // Repli : recopie complète sur la pile de données (sémantique d'arène, zéro free)
    int64_t* res = agni_array_new(len + 1);
    memcpy(res + 1, arr + 1, (size_t)len * sizeof(int64_t));
    res[1 + len] = val;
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
// quel), la promotion est sans effet (aucune copie).
// =========================================================================
static void* agni_promote_bytes(const void* val, uint64_t bytes, uint64_t entry_top, int64_t marks0) {
    if (agni_data_stack == NULL) {
        agni_init();
    }
    const char* v = (const char*)val;
    // Déjà sous le niveau d'entrée de la fonction : rien à faire
    if (v >= agni_data_stack && v < agni_data_stack + entry_top) {
        return (void*)val;
    }
    char* temp = (char*)agni_stack_alloc(bytes);     // zone temporaire au sommet
    memcpy(temp, val, bytes);
    agni_truncate_marks(marks0);                      // retire les marques de la fonction
    agni_data_stack_top = entry_top;                  // rollback au niveau d'entrée
    char* res = (char*)agni_stack_alloc(bytes);       // réallocation au niveau appelant
    memcpy(res, temp, bytes);
    return res;
}

int64_t* agni_array_promote(int64_t* arr, uint64_t entry_top, int64_t marks0) {
    if (!arr) {
        agni_panic("Promotion d'une श्रेणी nulle au retour (Null pointer)");
    }
    uint64_t bytes = ((uint64_t)arr[0] + 1) * sizeof(int64_t);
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
// =========================================================================

typedef struct {
    pthread_t thread;
    void* (*fn)(void*);
    void* arg;
    int64_t result;
    int is_done;
} agni_task_t;

void* agni_env_alloc(uint64_t bytes) {
    if (bytes == 0) bytes = 8;
    void* ptr = malloc(bytes);
    if (!ptr) agni_panic("Échec d'allocation d'environnement asynchrone");
    return ptr;
}

void agni_env_free(void* ptr) {
    if (ptr) free(ptr);
}

static void* agni_task_worker(void* raw_task) {
    agni_task_t* t = (agni_task_t*)raw_task;
    void* res = t->fn(t->arg);
    t->result = (int64_t)res;
    t->is_done = 1;
    // Nettoyage de la pile de données thread-locale
    if (agni_data_stack && agni_data_stack != MAP_FAILED) {
        munmap(agni_data_stack, agni_data_stack_cap);
        agni_data_stack = NULL;
        agni_data_stack_top = 0;
        agni_data_stack_cap = 0;
    }
    return NULL;
}

agni_task_t* agni_task_spawn(void* (*fn)(void*), void* arg) {
    agni_task_t* t = (agni_task_t*)malloc(sizeof(agni_task_t));
    if (!t) agni_panic("Échec d'allocation de coroutine / tâche");
    t->fn = fn;
    t->arg = arg;
    t->result = 0;
    t->is_done = 0;
    if (pthread_create(&t->thread, NULL, agni_task_worker, t) != 0) {
        agni_panic("Impossible de créer le thread de la coroutine");
    }
    return t;
}

int64_t agni_task_await(agni_task_t* task) {
    if (!task) return 0;
    pthread_join(task->thread, NULL);
    int64_t res = task->result;
    free(task);
    return res;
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
    agni_nadi_t* ch = (agni_nadi_t*)malloc(sizeof(agni_nadi_t));
    if (!ch) agni_panic("Échec d'allocation du canal (नाडी)");
    ch->buffer = (int64_t*)malloc(sizeof(int64_t) * cap);
    ch->capacity = cap;
    ch->head = 0;
    ch->tail = 0;
    ch->count = 0;
    ch->closed = 0;
    pthread_mutex_init(&ch->mutex, NULL);
    pthread_cond_init(&ch->not_empty, NULL);
    pthread_cond_init(&ch->not_full, NULL);
    return ch;
}

void agni_nadi_send(agni_nadi_t* ch, int64_t val) {
    if (!ch) return;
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
    if (!ch) return 0;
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
    return llabs(x);
}

void agni_virama(int64_t ms) {
    if (ms > 0) usleep(ms * 1000);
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
    fseek(f, 0, SEEK_SET);
    char* buf = (char*)agni_stack_alloc(sz + 1);
    size_t read_bytes = fread(buf, 1, sz, f);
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

char* agni_patha_pankti(void) {
    char temp[4096];
    if (!fgets(temp, sizeof(temp), stdin)) {
        return "";
    }
    size_t len = strlen(temp);
    if (len > 0 && temp[len - 1] == '\n') {
        temp[len - 1] = '\0';
        len--;
    }
    if (len > 0 && temp[len - 1] == '\r') {
        temp[len - 1] = '\0';
        len--;
    }
    char* buf = (char*)agni_stack_alloc(len + 1);
    memcpy(buf, temp, len + 1);
    return buf;
}

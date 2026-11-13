#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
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
    return agni_data_stack_top;
}

void agni_stack_restore(uint64_t mark) {
    if (mark <= agni_data_stack_cap) {
        agni_data_stack_top = mark;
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

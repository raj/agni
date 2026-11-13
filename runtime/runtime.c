#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
#include <sys/mman.h>

// Pile de données de 64 Mo gérée par le compilateur Agni (style Goose)
#define AGNI_STACK_DEFAULT_CAP (64 * 1024 * 1024)

static char* agni_data_stack = NULL;
static uint64_t agni_data_stack_top = 0;
static uint64_t agni_data_stack_cap = 0;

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

#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
static int64_t sumof(const int64_t* t, int64_t n) {
    int64_t s = 0;
    for (int64_t i = 0; i < n; i++) s += t[i];
    return s;
}
int main(void) {
    const int64_t n = 65536;
    int64_t* a = malloc((size_t)n * sizeof(int64_t));
    if (!a) return 1;
    for (int64_t i = 0; i < n; i++) a[i] = i % 1000;
    int64_t total = 0;
    for (int64_t r = 0; r < 2048; r++) total += sumof(a, n);
    printf("array_index %lld\n", (long long)(total % 1000000007));
    free(a);
    return 0;
}

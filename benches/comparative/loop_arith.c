#include <stdio.h>
#include <stdint.h>
static int64_t calc(int64_t a, int64_t b) { return (a * 3 + b) % 1000003; }
int main(void) {
    int64_t acc = 0;
    for (int64_t i = 0; i < 100000000; i++) {
        acc = (acc + calc(i, i / 7)) % 1000000007;
    }
    printf("loop_arith %lld\n", (long long)acc);
    return 0;
}

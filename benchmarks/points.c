#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>

typedef struct { bool some; int64_t x, y; } OptionPoint;

static OptionPoint make(int64_t i) { return i % 3 == 0 ? (OptionPoint){0} : (OptionPoint){true, i, i + 1}; }

int main(void) {
    int64_t sum = 0;
    for (int64_t i = 0; i < 50000000; i++) {
        OptionPoint point = make(i);
        if (point.some) sum = (sum + point.x * point.y) % 1000003;
    }
    printf("%lld\n", (long long)sum);
}

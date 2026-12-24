#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

static double *fill(int64_t n, double seed) {
    double *cells = malloc((size_t)(n * n) * sizeof *cells), value = seed;
    if (!cells) exit(1);
    for (int64_t i = 0; i < n * n; i++) {
        value = value * 1.5 + 0.25;
        if (value > 100.0) value -= 99.5;
        cells[i] = value;
    }
    return cells;
}

int main(void) {
    int64_t n = 500;
    double *a = fill(n, 0.5), *b = fill(n, 1.5), *c = calloc((size_t)(n * n), sizeof *c);
    if (!c) return 1;
    for (int64_t i = 0; i < n; i++)
        for (int64_t k = 0; k < n; k++) {
            double scale = a[i * n + k];
            for (int64_t j = 0; j < n; j++) c[i * n + j] += scale * b[k * n + j];
        }
    int64_t above = 0;
    for (int64_t i = 0; i < n * n; i++) above += c[i] > 900000.0;
    printf("%lld\n", (long long)above);
    free(a);
    free(b);
    free(c);
}

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

int main(void) {
    int64_t n = 20000000, capacity = 0, *marks = NULL;
    for (int64_t i = 0; i < n; i++) {
        if (i == capacity) {
            capacity = capacity ? capacity * 2 : 4;
            marks = realloc(marks, (size_t)capacity * sizeof *marks);
            if (!marks) return 1;
        }
        marks[i] = 1;
    }
    for (int64_t i = 2; i * i < n; i++)
        if (marks[i] == 1)
            for (int64_t j = i * i; j < n; j += i) marks[j] = 0;
    int64_t count = 0;
    for (int64_t k = 2; k < n; k++) count += marks[k];
    printf("%lld\n", (long long)count);
    free(marks);
}

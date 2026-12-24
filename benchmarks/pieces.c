#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int64_t total(int64_t round) {
    char **pieces = NULL;
    size_t count = 0, capacity = 0;
    for (int64_t i = 0; i < 8; i++) {
        char text[48];
        size_t size = (size_t)snprintf(text, sizeof text, "%lld:%lld", (long long)round, (long long)i) + 1;
        if (count == capacity) {
            capacity = capacity ? capacity * 2 : 4;
            pieces = realloc(pieces, capacity * sizeof *pieces);
            if (!pieces) exit(1);
        }
        if (!(pieces[count] = malloc(size))) exit(1);
        memcpy(pieces[count++], text, size);
    }
    int64_t length = 0;
    for (size_t i = 0; i < count; i++) {
        length += (int64_t)strlen(pieces[i]);
        free(pieces[i]);
    }
    free(pieces);
    return length;
}

int main(void) {
    int64_t sum = 0;
    for (int64_t round = 0; round < 500000; round++) sum += total(round);
    printf("%lld\n", (long long)sum);
}

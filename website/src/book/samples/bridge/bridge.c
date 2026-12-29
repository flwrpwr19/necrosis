#include <stdint.h>

extern int64_t double_value(int64_t);

int64_t adjust(int64_t value) {
    return double_value(value + 1);
}

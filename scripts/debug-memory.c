/* Has the runtime in Necrosis take every block with malloc, so that AddressSanitizer sees each
 * release. Only `native-backend.py --sanitize` links this. */
#include <stdint.h>

/* The memory of the runtime, and the place of `NO_CLASSES` there. See runtime/src/blocks.nc. */
extern int64_t necrosis_state[40];
enum { NO_CLASSES = 160 / 8 };

__attribute__((constructor)) static void use_malloc(void) {
    necrosis_state[NO_CLASSES] = 1;
}

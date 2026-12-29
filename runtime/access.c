/* What the runtime in Necrosis needs of the private part of the one in C, whose text comes
   before this one. */
void *necrosis_rt_new_text(int64_t length) { return string_alloc((size_t)length); }
int64_t necrosis_rt_region_take(int64_t region, int64_t size) {
    return (int64_t)(uintptr_t)allocate_in_region((Region *)(uintptr_t)region, (size_t)size);
}
_Noreturn void necrosis_rt_exit(int64_t code) { exit((int)code); }

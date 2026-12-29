/* What the runtime in Necrosis needs of the private part of the one in C, whose text comes
   before this one. */
void *necrosis_rt_new_text(int64_t length) { return string_alloc((size_t)length); }
int64_t necrosis_rt_region_take(int64_t region, int64_t size) {
    return (int64_t)(uintptr_t)allocate_in_region((Region *)(uintptr_t)region, (size_t)size);
}

/* What the one in C needs of `output.nc`, which has the output. Both have rites of the same
   names, so those in C get others by flags: `necrosis_rt_c_exit` is its `exit`. */
#ifdef necrosis_rt_flush
#undef necrosis_rt_exit
#undef necrosis_rt_print_str
#undef necrosis_rt_show
#undef necrosis_rt_print_float
#undef necrosis_rt_read_line
#undef necrosis_rt_read_all
_Noreturn void necrosis_rt_exit(int64_t code);
void necrosis_rt_print_str(const void *text);
void necrosis_rt_show(void);

/* A lesion in C has written its message, and what the program has printed comes after it. */
_Noreturn void necrosis_rt_c_exit(int code) { necrosis_rt_exit(code); }

void necrosis_rt_print_float(uint64_t bits) {
    const void *text = necrosis_rt_display_float(bits);
    necrosis_rt_print_str(text);
    necrosis_rt_release(text);
}

void *necrosis_rt_read_line(void) {
    necrosis_rt_show();
    return necrosis_rt_c_read_line();
}
void *necrosis_rt_read_all(void) {
    necrosis_rt_show();
    return necrosis_rt_c_read_all();
}
#endif

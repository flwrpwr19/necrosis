/* What the runtime in C, whose text comes before this one, needs of `output.nc`, which has
   the output. Both have rites of the same names, so those in C get others by flags:
   `necrosis_rt_c_exit` is its `exit`. */
#ifdef necrosis_rt_flush
#undef necrosis_rt_exit
#undef necrosis_rt_show
#undef necrosis_rt_read_line
#undef necrosis_rt_read_all
_Noreturn void necrosis_rt_exit(int64_t code);
void necrosis_rt_show(void);

/* A lesion in C has written its message, and what the program has printed comes after it. */
_Noreturn void necrosis_rt_c_exit(int code) { necrosis_rt_exit(code); }

void *necrosis_rt_read_line(void) {
    necrosis_rt_show();
    return necrosis_rt_c_read_line();
}
void *necrosis_rt_read_all(void) {
    necrosis_rt_show();
    return necrosis_rt_c_read_all();
}
#endif

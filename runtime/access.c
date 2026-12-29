/* What the runtime in C, whose text comes before this one, needs of `output.nc`, which has
   the output. Both have a rite `exit`, so the one in C gets another name by a flag, as all
   rites do that both have. */
#ifdef necrosis_rt_flush
#undef necrosis_rt_exit
_Noreturn void necrosis_rt_exit(int64_t code);

/* A lesion in C has written its message, and what the program has printed comes after it. */
_Noreturn void necrosis_rt_c_exit(int code) { necrosis_rt_exit(code); }
#endif

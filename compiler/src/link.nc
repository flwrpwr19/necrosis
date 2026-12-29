// Links objects to a program for macOS on ARM64. It uses only the library of the system.
//
// It never guesses: what it does not know is an error, and then another linker has to do
// the work.

graft std::collections::Vec;
graft std::fmt;
graft macho_program;
graft macho_read;
graft reach;
graft signature;

/// The oldest system that knows the form in which the program has its pointers, macOS 12.
fossil OLDEST: int = 786432;

/// What the library of the system has: the names in our runtime, those that a C compiler can
/// use in their place, and `labs` and `write`, which a program may declare itself. In an
/// object each one has another `_` before it.
fossil SYSTEM_NAMES: str = "__chkstk_darwin __close_nocancel __error __lseek __open_nocancel __poll_nocancel __read_nocancel __stack_chk_fail __stack_chk_guard __stderrp __stdinp __stdoutp __write_nocancel atexit bzero clearerr exit fclose ferror fgetc fmod fopen fprintf fputc fputs fread free fwrite getchar getenv isatty malloc memchr memcmp memcpy printf puts realloc snprintf strerror strlen calloc memmove memset putchar putc vfprintf vsnprintf strcmp strncmp strcpy abort __memcpy_chk __memmove_chk __memset_chk __snprintf_chk __vsnprintf_chk __strcpy_chk __sprintf_chk labs write";

rite check_names(outside: &Vec[str]) -> Result[int, str] {
    vessel known = SYSTEM_NAMES.split(" ");
    for i in 0..outside.len() {
        vessel mut is_known = false;
        for name in 0..known.len() {
            if "_" ++ known[name] == outside[i] {
                is_known = true;
                break;
            }
        }
        if !is_known {
            return Err(fmt::format("the name {}, which no object has and we do not know", outside[i]));
        }
    }
    return Ok(0);
}

/// Write a program with its signature to `out`, which has to be empty. `objects` has all
/// objects one after another, and `ends` the place where each one stops. After an error,
/// `out` is of no use.
expose rite program(objects: &Vec[int], ends: &Vec[int], out: &mut Vec[int]) -> Result[int, str] {
    vessel mut parts = Vec::new();
    vessel mut symbols = Vec::new();
    vessel mut names = Vec::new();
    vessel mut fixes = Vec::new();
    vessel mut versions = Vec::new();
    vessel mut start = 0;
    for file in 0..ends.len() {
        macho_read::read(objects, start, ends[file], file, &mut parts, &mut symbols, &mut names, &mut fixes, &mut versions)?;
        start = ends[file];
    }
    vessel mut targets = Vec::new();
    vessel mut kept = Vec::new();
    vessel mut outside = Vec::new();
    reach::from_main(&parts, &symbols, &names, &fixes, &mut targets, &mut kept, &mut outside)?;
    if versions[0] < OLDEST {
        return Err("objects for a system before macOS 12");
    }
    check_names(&outside)?;
    vessel text_size = macho_program::write(objects, &parts, &symbols, &names, &fixes, &targets, &kept, &outside, &versions, &mut *out)?;
    signature::add(&mut *out, text_size);
    return Ok(0);
}

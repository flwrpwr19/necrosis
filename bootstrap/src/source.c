/* A source seed for the scalar subset. Signatures are indexed before bodies
 * are lowered so forward calls and recursion use the same checked MIR path. */
#define _POSIX_C_SOURCE 200809L
#include <float.h>
#include <inttypes.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

enum token {
    END = 0, IDENT = 256, INTEGER, DECIMAL, CHARACTER, STRING, ARROW, SCOPE, RANGE,
    EQ, NE, LE, GE, AND, OR, CONCAT, FAT_ARROW
};
enum tissue { VOID, INT, BOOL, STR, FLOAT, CHAR, MUT_INT, MUT_BOOL, MUT_STR, MUT_FLOAT, MUT_CHAR, FORMAT_VECTOR };
static const char *const tissue_name[] = {
    "void", "int", "bool", "str", "float", "char",
    "mut_int_ref", "mut_bool_ref", "mut_str_ref", "mut_float_ref", "mut_char_ref", "str_vec"
};

static enum tissue referent(enum tissue type) {
    return type >= MUT_INT && type <= MUT_CHAR ? type - MUT_INT + INT : VOID;
}

static enum tissue reference_to(enum tissue type) {
    return type >= INT && type <= CHAR ? type - INT + MUT_INT : VOID;
}
_Static_assert(sizeof(double) == sizeof(uint64_t) && FLT_RADIX == 2 &&
               DBL_MANT_DIG == 53 && DBL_MAX_EXP == 1024, "binary64 double required");

typedef struct {
    enum tissue type;
    bool temporary;
    union { size_t index; int64_t integer; uint64_t bits; };
} Value;

typedef struct { uint32_t offset, line, column; } Position;

typedef struct {
    FILE *input;
    off_t base;
    size_t module;
    Position here, start;
    int byte, token;
    char *text;
    size_t length, capacity;
} Lexer;

static const char *source_label = "source";

static _Noreturn void source_error(Position at, const char *message) {
    fprintf(stderr, "%s:%" PRIu32 ":%" PRIu32 ": %s\n", source_label, at.line, at.column, message);
    exit(1);
}

static _Noreturn void io_error(void) {
    fputs("source: could not read, allocate, or write bootstrap scratch\n", stderr);
    exit(1);
}

static void *grow(void *items, size_t *capacity, size_t width, size_t initial) {
    if (*capacity > SIZE_MAX / width / 2) io_error();
    *capacity = *capacity ? *capacity * 2 : initial;
    items = realloc(items, *capacity * width);
    if (!items) io_error();
    return items;
}

static char *copy_name(const Lexer *lex) {
    char *name = strdup(lex->text);
    if (!name) io_error();
    return name;
}

static bool alpha(int byte) {
    return byte == '_' || (byte >= 'a' && byte <= 'z') || (byte >= 'A' && byte <= 'Z');
}

static bool digit(int byte) {
    return byte >= '0' && byte <= '9';
}

static bool space(int byte) {
    return byte == ' ' || byte == '\t' || byte == '\r' || byte == '\n' || byte == '\v' || byte == '\f';
}

static void advance(Lexer *lex) {
    if (lex->byte == EOF) return;
    if (lex->here.offset == UINT32_MAX) source_error(lex->here, "source exceeds MIR offset range");
    ++lex->here.offset;
    if (lex->byte == '\n') {
        ++lex->here.line;
        lex->here.column = 1;
    } else {
        ++lex->here.column;
    }
    lex->byte = fgetc(lex->input);
    if (lex->byte == EOF && ferror(lex->input)) io_error();
}

static void append(Lexer *lex, int byte) {
    if (lex->length == lex->capacity) lex->text = grow(lex->text, &lex->capacity, 1, 32);
    lex->text[lex->length++] = (char)byte;
}

static int escaped(Lexer *lex) {
    int byte = lex->byte;
    switch (byte) {
        case '0': return 0;
        case 'n': return '\n';
        case 'r': return '\r';
        case 't': return '\t';
        case '\'': case '"': case '\\': return byte;
        default: source_error(lex->here, "unsupported string escape");
    }
}

static void block_comment(Lexer *lex, Position start) {
    advance(lex);
    size_t depth = 1;
    while (depth) {
        int byte = lex->byte;
        if (byte == EOF) source_error(start, "unterminated block comment");
        advance(lex);
        if (byte == '/' && lex->byte == '*') {
            ++depth;
            advance(lex);
        } else if (byte == '*' && lex->byte == '/') {
            --depth;
            advance(lex);
        }
    }
}

static void next(Lexer *lex) {
    while (true) {
        while (space(lex->byte)) advance(lex);
        lex->start = lex->here;
        if (lex->byte != '/') break;
        advance(lex);
        if (lex->byte == '*') {
            block_comment(lex, lex->start);
        } else if (lex->byte == '/') {
            while (lex->byte != EOF && lex->byte != '\n') advance(lex);
        } else {
            lex->token = '/';
            return;
        }
    }
    lex->length = 0;
    int byte = lex->byte;
    if (byte == EOF) {
        lex->token = END;
        return;
    }
    if (alpha(byte) || digit(byte)) {
        lex->token = alpha(byte) ? IDENT : INTEGER;
        do {
            append(lex, lex->byte);
            advance(lex);
        } while (alpha(lex->byte) || digit(lex->byte));
        if (lex->token == INTEGER && lex->byte == '.') {
            int lookahead = fgetc(lex->input);
            if (lookahead != EOF && ungetc(lookahead, lex->input) == EOF) io_error();
            if (lookahead == EOF && ferror(lex->input)) io_error();
            if (digit(lookahead)) {
                lex->token = DECIMAL;
                do {
                    append(lex, lex->byte);
                    advance(lex);
                } while (alpha(lex->byte) || digit(lex->byte));
            }
        }
        append(lex, 0);
        --lex->length;
        return;
    }
    advance(lex);
    if (byte == '"' || byte == '\'') {
        while (lex->byte != byte) {
            if (lex->byte == EOF || lex->byte == '\n' || lex->byte == 0)
                source_error(lex->start, "unterminated quoted literal");
            int value = lex->byte;
            if (value == '\\') {
                advance(lex);
                value = escaped(lex);
            }
            append(lex, value);
            advance(lex);
        }
        advance(lex);
        lex->token = byte == '"' ? STRING : CHARACTER;
        return;
    }
    static const struct { int first, second, token; } pairs[] = {
        {'-', '>', ARROW}, {':', ':', SCOPE}, {'.', '.', RANGE},
        {'=', '=', EQ}, {'=', '>', FAT_ARROW}, {'!', '=', NE}, {'<', '=', LE}, {'>', '=', GE},
        {'&', '&', AND}, {'|', '|', OR}, {'+', '+', CONCAT}
    };
    for (size_t i = 0; i < sizeof(pairs) / sizeof(*pairs); ++i) {
        if (byte == pairs[i].first && lex->byte == pairs[i].second) {
            lex->token = pairs[i].token;
            advance(lex);
            return;
        }
    }
    if (byte <= 0 || !strchr("(){};,:=+-*%!<>&", byte))
        source_error(lex->start, "unsupported source character");
    lex->token = byte;
}

static void seek_lexer(Lexer *lex, Position at) {
    if (at.offset > INT64_MAX - lex->base ||
        fseeko(lex->input, lex->base + at.offset, SEEK_SET) != 0) io_error();
    lex->here = at;
    lex->byte = fgetc(lex->input);
    if (lex->byte == EOF && ferror(lex->input)) io_error();
    next(lex);
}

static bool accept(Lexer *lex, int token) {
    if (lex->token != token) return false;
    next(lex);
    return true;
}

static void expect(Lexer *lex, int token, const char *message) {
    if (!accept(lex, token)) source_error(lex->start, message);
}

static bool word(const Lexer *lex, const char *name) {
    return lex->token == IDENT && strcmp(lex->text, name) == 0;
}

static bool accept_word(Lexer *lex, const char *name) {
    if (!word(lex, name)) return false;
    next(lex);
    return true;
}

static char *identifier(Lexer *lex) {
    static const char *const reserved[] = {
        "rite", "return", "vessel", "mut", "if", "else", "while", "for",
        "in", "true", "false", "void", "int", "bool", "str", "graft",
        "extern", "panic", "io", "fmt", "break", "continue", "match", "float", "char", "fossil", "expose"
    };
    if (lex->token != IDENT) source_error(lex->start, "expected an identifier");
    for (size_t i = 0; i < sizeof(reserved) / sizeof(*reserved); ++i) {
        if (word(lex, reserved[i])) source_error(lex->start, "expected a non-keyword identifier");
    }
    char *name = copy_name(lex);
    next(lex);
    return name;
}

static enum tissue parse_tissue(Lexer *lex, bool allow_void) {
    for (enum tissue type = allow_void ? VOID : INT; type <= CHAR; ++type) {
        if (accept_word(lex, tissue_name[type])) return type;
    }
    source_error(lex->start, "expected a supported tissue");
}

typedef struct { char *name; enum tissue type; } Parameter;
typedef struct {
    char *name;
    size_t symbol, module;
    enum tissue result;
    Parameter *params;
    size_t count;
    Position declaration, body;
    bool external, exported, exposed;
} Rite;
typedef struct { Rite *items; size_t count, capacity; } Rites;

typedef struct {
    char *name;
    Value value;
    char *bytes;
    size_t length, module;
    Position declaration;
    bool exposed;
} Fossil;
typedef struct { Fossil *items; size_t count, capacity; } Fossils;

static Value literal(Lexer *lex, bool negative);

typedef struct { char *name; size_t module; Position declaration; } Import;
typedef struct {
    char *name;
    Import *imports;
    size_t count, capacity;
} Module;
typedef struct { Module *items; size_t count, capacity; const char *directory; } Modules;

static int compare_names(size_t left_module, const char *left, size_t right_module, const char *right) {
    if (left_module != right_module) return left_module < right_module ? -1 : 1;
    return strcmp(left, right);
}

static int compare_imports(const void *left, const void *right) {
    return strcmp(((const Import *)left)->name, ((const Import *)right)->name);
}

static size_t module_index(Modules *modules, char *name) {
    for (size_t i = 1; i < modules->count; ++i) {
        if (strcmp(modules->items[i].name, name) == 0) {
            free(name);
            return i;
        }
    }
    if (modules->count == modules->capacity)
        modules->items = grow(modules->items, &modules->capacity, sizeof(*modules->items), 8);
    modules->items[modules->count] = (Module){.name = name};
    return modules->count++;
}

static void index_import(Lexer *lex, Modules *modules, Position declaration) {
    char *module = identifier(lex);
    expect(lex, SCOPE, "expected '::' after graft module");
    if (strcmp(module, "std") == 0) {
        free(module);
        if (!accept_word(lex, "io") && !accept_word(lex, "fmt"))
            source_error(lex->start, "expected graft std::io or std::fmt");
        expect(lex, ';', "expected ';' after graft");
        return;
    }
    if (!modules->directory || !*modules->directory)
        source_error(declaration, "module graft requires NECROSIS_BOOTSTRAP_MODULE_DIR");
    size_t target = module_index(modules, module);
    char *name = identifier(lex);
    expect(lex, ';', "expected ';' after graft");
    Module *owner = &modules->items[lex->module];
    if (owner->count == owner->capacity)
        owner->imports = grow(owner->imports, &owner->capacity, sizeof(*owner->imports), 8);
    owner->imports[owner->count++] = (Import){name, target, declaration};
}

static FILE *open_module(const Modules *modules, size_t index) {
    const char *name = modules->items[index].name;
    size_t directory = strlen(modules->directory), length = strlen(name);
    if (directory > SIZE_MAX - length - 5) io_error();
    char *path = malloc(directory + length + 5);
    if (!path) io_error();
    snprintf(path, directory + length + 5, "%s/%s.nc", modules->directory, name);
    FILE *input = fopen(path, "rb");
    if (!input) {
        fprintf(stderr, "source: could not open module %s\n", path);
        exit(1);
    }
    free(path);
    return input;
}

static int compare_fossils(const void *left, const void *right) {
    const Fossil *a = left, *b = right;
    return compare_names(a->module, a->name, b->module, b->name);
}

static void index_fossil(Lexer *lex, Fossils *fossils, Position declaration, bool exposed) {
    Fossil fossil = {
        .declaration = declaration, .name = identifier(lex), .module = lex->module, .exposed = exposed
    };
    expect(lex, ':', "expected ':' before fossil tissue");
    enum tissue type = parse_tissue(lex, false);
    expect(lex, '=', "expected '=' before fossil initializer");
    if (lex->token == STRING) {
        fossil.value.type = STR;
        fossil.length = lex->length;
        if (fossil.length) {
            fossil.bytes = malloc(fossil.length);
            if (!fossil.bytes) io_error();
            memcpy(fossil.bytes, lex->text, fossil.length);
        }
        next(lex);
    } else {
        bool negative = accept(lex, '-');
        fossil.value = literal(lex, negative);
    }
    if (fossil.value.type != type) source_error(declaration, "fossil tissue mismatch");
    expect(lex, ';', "expected ';' after fossil initializer");
    if (fossils->count == fossils->capacity)
        fossils->items = grow(fossils->items, &fossils->capacity, sizeof(*fossils->items), 16);
    fossils->items[fossils->count++] = fossil;
}

static int compare_rites(const void *left, const void *right) {
    const Rite *a = left, *b = right;
    return compare_names(a->module, a->name, b->module, b->name);
}

static void index_rites(Lexer *lex, Modules *modules, Rites *rites, Fossils *fossils) {
    while (word(lex, "graft")) {
        Position declaration = lex->start;
        next(lex);
        index_import(lex, modules, declaration);
    }
    while (lex->token != END) {
        Position declaration = lex->start;
        bool exposed = accept_word(lex, "expose");
        if (accept_word(lex, "fossil")) {
            index_fossil(lex, fossils, declaration, exposed);
            continue;
        }
        Rite rite = {
            .symbol = rites->count, .module = lex->module, .declaration = declaration, .exposed = exposed
        };
        size_t parameter_capacity = 0;
        bool foreign = accept_word(lex, "extern");
        if (foreign) {
            if (lex->token != STRING || lex->length != 1 || lex->text[0] != 'C')
                source_error(lex->start, "expected extern \"C\"");
            next(lex);
        }
        if (!accept_word(lex, "rite")) source_error(lex->start, "expected a rite declaration");
        rite.name = identifier(lex);
        expect(lex, '(', "expected '(' after rite name");
        if (lex->token != ')') {
            while (true) {
                char *name = identifier(lex);
                for (size_t i = 0; i < rite.count; ++i) {
                    if (strcmp(rite.params[i].name, name) == 0)
                        source_error(lex->start, "duplicate parameter");
                }
                expect(lex, ':', "expected ':' before parameter tissue");
                bool borrowed = accept(lex, '&');
                if (borrowed && !accept_word(lex, "mut")) source_error(lex->start, "expected '&mut' parameter");
                enum tissue type = parse_tissue(lex, false);
                if (borrowed) type = reference_to(type);
                if (foreign && type != INT) source_error(lex->start, "C parameters must be int");
                if (rite.count == parameter_capacity)
                    rite.params = grow(rite.params, &parameter_capacity, sizeof(*rite.params), 2);
                rite.params[rite.count++] = (Parameter){name, type};
                if (!accept(lex, ',') || lex->token == ')') break;
            }
        }
        expect(lex, ')', "expected ')' after parameters");
        if (accept(lex, ARROW)) rite.result = parse_tissue(lex, true);
        if (foreign && rite.result != VOID && rite.result != INT)
            source_error(lex->start, "C results must be int or void");
        rite.external = foreign && accept(lex, ';');
        rite.exported = foreign && !rite.external;
        if (lex->module == 0 && strcmp(rite.name, "main") == 0 &&
            (foreign || rite.count || (rite.result != VOID && rite.result != INT)))
            source_error(rite.declaration, "main must be parameterless and return void or int");
        if (!rite.external) {
            rite.body = lex->start;
            expect(lex, '{', "expected a rite body");
            size_t depth = 1;
            while (depth) {
                if (lex->token == END) source_error(lex->start, "unterminated rite body");
                if (lex->token == '{') ++depth;
                if (lex->token == '}') --depth;
                next(lex);
            }
        }
        if (rites->count == rites->capacity)
            rites->items = grow(rites->items, &rites->capacity, sizeof(*rites->items), 16);
        rites->items[rites->count++] = rite;
    }
}

static const Rite *find_rite(const Rites *rites, size_t module, char *name) {
    Rite key = {.module = module, .name = name};
    return bsearch(&key, rites->items, rites->count, sizeof(key), compare_rites);
}

static const Fossil *find_fossil(const Fossils *fossils, size_t module, char *name) {
    Fossil key = {.module = module, .name = name};
    return fossils->count ? bsearch(&key, fossils->items, fossils->count, sizeof(key), compare_fossils) : NULL;
}

static const Import *find_import(const Module *module, char *name) {
    Import key = {.name = name};
    return module->count ? bsearch(&key, module->imports, module->count, sizeof(key), compare_imports) : NULL;
}

static void check_index(Modules *modules, Rites *rites, Fossils *fossils, Position end) {
    source_label = modules->items[0].name;
    if (!rites->count) source_error(end, "expected at least one rite");
    qsort(rites->items, rites->count, sizeof(*rites->items), compare_rites);
    for (size_t i = 1; i < rites->count; ++i) {
        Rite *rite = &rites->items[i];
        source_label = modules->items[rite->module].name;
        if (compare_rites(rite - 1, rite) == 0) source_error(rite->declaration, "duplicate rite name");
    }
    if (fossils->count) qsort(fossils->items, fossils->count, sizeof(*fossils->items), compare_fossils);
    for (size_t i = 1; i < fossils->count; ++i) {
        Fossil *fossil = &fossils->items[i];
        source_label = modules->items[fossil->module].name;
        if (compare_fossils(fossil - 1, fossil) == 0)
            source_error(fossil->declaration, "duplicate fossil name");
    }
    for (size_t i = 0; i < modules->count; ++i) {
        Module *module = &modules->items[i];
        source_label = module->name;
        if (module->count) qsort(module->imports, module->count, sizeof(*module->imports), compare_imports);
        for (size_t j = 0; j < module->count; ++j) {
            Import *import = &module->imports[j];
            if (j && compare_imports(import - 1, import) == 0)
                source_error(import->declaration, "duplicate graft name");
            if (find_rite(rites, i, import->name) || find_fossil(fossils, i, import->name))
                source_error(import->declaration, "graft conflicts with a local declaration");
            const Rite *rite = find_rite(rites, import->module, import->name);
            const Fossil *fossil = find_fossil(fossils, import->module, import->name);
            if (!(rite && rite->exposed) && !(fossil && fossil->exposed))
                source_error(import->declaration, "graft requires an exposed declaration");
        }
    }
}

typedef struct { enum tissue *items; size_t count, capacity; } Slots;
typedef struct { char *name; size_t index; bool mutable; } Local;
typedef struct { Local *items; size_t count, capacity; } Locals;

typedef struct { off_t *items; size_t count, capacity; } Fixups;
typedef struct { size_t *items; size_t count, capacity; } Loans;
typedef struct Loop {
    struct Loop *parent;
    Fixups breaks, continues;
    size_t check;
    bool range;
} Loop;

typedef struct {
    Lexer *lex;
    const Rites *rites;
    const Fossils *fossils;
    const Module *module;
    const Rite *rite;
    FILE *instructions;
    Slots locals, temps;
    Locals active;
    Loans loans;
    Loop *loop;
    size_t blocks, depth;
} Parser;

static size_t slot(Slots *slots, enum tissue type) {
    if (slots->count == slots->capacity)
        slots->items = grow(slots->items, &slots->capacity, sizeof(*slots->items), 16);
    slots->items[slots->count] = type;
    return slots->count++;
}

static size_t bind(Parser *parser, char *name, enum tissue type, bool mutable) {
    Locals *locals = &parser->active;
    if (locals->count == locals->capacity)
        locals->items = grow(locals->items, &locals->capacity, sizeof(*locals->items), 16);
    size_t index = slot(&parser->locals, type);
    locals->items[locals->count++] = (Local){name, index, mutable};
    return index;
}

static const Local *find_local(const Parser *parser, const char *name) {
    for (size_t i = parser->active.count; i > 0; --i) {
        const Local *item = &parser->active.items[i - 1];
        if (strcmp(item->name, name) == 0) return item;
    }
    return NULL;
}

static Local local(Parser *parser, const char *name, Position at) {
    const Local *item = find_local(parser, name);
    if (!item) source_error(at, "unknown local name");
    return *item;
}

static void end_scope(Parser *parser, size_t mark) {
    while (parser->active.count > mark) free(parser->active.items[--parser->active.count].name);
}

static void enter(Parser *parser) {
    if (++parser->depth > 256) source_error(parser->lex->start, "source nesting exceeds seed limit");
}

static Value immediate(enum tissue type, int64_t number) {
    return (Value){.type = type, .integer = number};
}

static Value temp(Parser *parser, enum tissue type) {
    return (Value){.type = type, .temporary = true, .index = slot(&parser->temps, type)};
}

static void operand(FILE *out, Value value) {
    if (value.temporary) fprintf(out, "%%%zu", value.index);
    else if (value.type == BOOL) fputs(value.integer ? "true" : "false", out);
    else if (value.type == FLOAT) fprintf(out, "f64:%016" PRIx64, value.bits);
    else if (value.type == CHAR) fprintf(out, "char:%" PRIx64, value.bits);
    else fprintf(out, "%" PRId64, value.integer);
}

static void at(Parser *parser, Position location, const char *op) {
    fprintf(parser->instructions, "  at %zu:%" PRIu32 ":%" PRIu32 " %s",
            parser->lex->module, location.offset, parser->lex->start.offset, op);
}

static void store(Parser *parser, Position location, size_t index, Value value) {
    at(parser, location, "store");
    fprintf(parser->instructions, " %zu ", index);
    operand(parser->instructions, value);
    fputc('\n', parser->instructions);
}

static void check_loan(const Parser *parser, Position location, size_t index) {
    for (size_t i = parser->loans.count; i > 0; --i) {
        if (parser->loans.items[i - 1] == index)
            source_error(location, "local is already mutably borrowed by this call");
    }
}

static Value load(Parser *parser, Position location, size_t index) {
    check_loan(parser, location, index);
    Value result = temp(parser, parser->locals.items[index]);
    at(parser, location, "load");
    fprintf(parser->instructions, " %zu %zu\n", result.index, index);
    return result;
}

static void require_type(Value value, enum tissue type, Position at) {
    if (value.type != type) source_error(at, "tissue mismatch");
}

static Value binary(Parser *parser, Position location, const char *op,
                    enum tissue result_type, Value left, Value right) {
    Value result = temp(parser, result_type);
    at(parser, location, op);
    fprintf(parser->instructions, " %zu ", result.index);
    operand(parser->instructions, left);
    fputc(' ', parser->instructions);
    operand(parser->instructions, right);
    fputc('\n', parser->instructions);
    return result;
}

static void begin_block(Parser *parser) {
    ++parser->blocks;
    fputs("block\n", parser->instructions);
}

static void jump(Parser *parser, size_t target) {
    fprintf(parser->instructions, "  jump %zu\n", target);
}

/* Branch targets are patched in a rite-local disk spool. Each field has a
 * fixed width, so patching neither shifts bytes nor needs an in-memory CFG. */
static off_t hole(Parser *parser) {
    off_t position = ftello(parser->instructions);
    if (position < 0) io_error();
    fputs("                    ", parser->instructions);
    return position;
}

static void patch(Parser *parser, off_t position, size_t target) {
    FILE *out = parser->instructions;
    off_t end = ftello(out);
    if (end < 0 || fseeko(out, position, SEEK_SET) != 0) io_error();
    fprintf(out, "%20zu", target);
    if (fseeko(out, end, SEEK_SET) != 0) io_error();
}

static off_t jump_hole(Parser *parser) {
    fputs("  jump ", parser->instructions);
    off_t position = hole(parser);
    fputc('\n', parser->instructions);
    return position;
}

static void defer_jump(Parser *parser, Fixups *fixups) {
    if (fixups->count == fixups->capacity)
        fixups->items = grow(fixups->items, &fixups->capacity, sizeof(*fixups->items), 4);
    fixups->items[fixups->count++] = jump_hole(parser);
}

static void patch_jumps(Parser *parser, Fixups *fixups) {
    for (size_t i = 0; i < fixups->count; ++i) patch(parser, fixups->items[i], parser->blocks);
    free(fixups->items);
}

typedef struct { off_t yes, no; } Branch;

static Branch branch(Parser *parser, Value condition, Position at) {
    require_type(condition, BOOL, at);
    fputs("  branch ", parser->instructions);
    operand(parser->instructions, condition);
    fputc(' ', parser->instructions);
    off_t yes = hole(parser);
    fputc(' ', parser->instructions);
    off_t no = hole(parser);
    fputc('\n', parser->instructions);
    return (Branch){yes, no};
}

static Value expression(Parser *parser, unsigned minimum);
static Value scalar_match(Parser *parser, Position location, bool *live, bool value_context);

/* References in the seed are scoped to calls. A parameter may be
 * dereferenced or reborrowed, but cannot be stored or returned. */
static Value borrow_argument(Parser *parser, enum tissue type) {
    Lexer *lex = parser->lex;
    Position location = lex->start;
    expect(lex, '&', "expected an explicit '&mut' argument");
    if (!accept_word(lex, "mut")) source_error(lex->start, "expected 'mut' after '&'");
    bool reborrow = accept(lex, '*');
    char *name = identifier(lex);
    Local place = local(parser, name, location);
    free(name);
    check_loan(parser, location, place.index);
    enum tissue place_type = parser->locals.items[place.index];
    Value result;
    if (reborrow) {
        if (place_type != type) source_error(location, "reference argument tissue mismatch");
        result = load(parser, location, place.index);
    } else {
        if (!place.mutable) source_error(location, "borrow requires a mutable vessel");
        if (reference_to(place_type) != type) source_error(location, "reference argument tissue mismatch");
        result = temp(parser, type);
        at(parser, location, "borrow_local");
        fprintf(parser->instructions, " %zu %zu\n", result.index, place.index);
    }
    Loans *loans = &parser->loans;
    if (loans->count == loans->capacity)
        loans->items = grow(loans->items, &loans->capacity, sizeof(*loans->items), 4);
    loans->items[loans->count++] = place.index;
    return result;
}

static Local reference_parameter(Parser *parser, Position location) {
    char *name = identifier(parser->lex);
    Local place = local(parser, name, location);
    free(name);
    if (!referent(parser->locals.items[place.index]))
        source_error(location, "dereference requires a mutable reference parameter");
    return place;
}

static Value call(Parser *parser, Position location, char *name) {
    Lexer *lex = parser->lex;
    const Rite *rite = find_rite(parser->rites, lex->module, name);
    if (!rite) {
        const Import *import = find_import(parser->module, name);
        if (import) {
            rite = find_rite(parser->rites, import->module, name);
            if (rite && !rite->exposed) rite = NULL;
        }
    }
    if (!rite) source_error(location, "unknown rite");
    expect(lex, '(', "expected '(' for a call");
    size_t count = rite->count;
    if (count > SIZE_MAX / sizeof(Value)) io_error();
    Value *arguments = count ? malloc(count * sizeof(*arguments)) : NULL;
    if (count && !arguments) io_error();
    size_t active_loans = parser->loans.count;
    for (size_t i = 0; i < count; ++i) {
        if (i) expect(lex, ',', "expected ',' between arguments");
        if (lex->token == ')') source_error(lex->start, "too few arguments");
        if (referent(rite->params[i].type))
            arguments[i] = borrow_argument(parser, rite->params[i].type);
        else
            arguments[i] = expression(parser, 1);
        require_type(arguments[i], rite->params[i].type, location);
    }
    if (count) accept(lex, ',');
    expect(lex, ')', "expected ')' after arguments");
    Value result = rite->result == VOID ? immediate(VOID, 0) : temp(parser, rite->result);
    at(parser, location, "call");
    if (result.type == VOID) fputs(" _ ", parser->instructions);
    else fprintf(parser->instructions, " %zu ", result.index);
    fprintf(parser->instructions, "@%zu", rite->symbol);
    for (size_t i = 0; i < count; ++i) {
        fputc(' ', parser->instructions);
        operand(parser->instructions, arguments[i]);
    }
    fputc('\n', parser->instructions);
    free(arguments);
    parser->loans.count = active_loans;
    return result;
}

static int64_t integer(Lexer *lex, bool negative) {
    uint64_t limit = (uint64_t)INT64_MAX + negative;
    uint64_t value = 0;
    for (size_t i = 0; i < lex->length; ++i) {
        unsigned char byte = (unsigned char)lex->text[i];
        if (byte == '_') {
            if (i == 0 || i + 1 == lex->length || !digit(lex->text[i - 1]) || !digit(lex->text[i + 1]))
                source_error(lex->start, "invalid integer separator");
            continue;
        }
        if (!digit(byte)) source_error(lex->start, "unsupported integer literal");
        unsigned d = byte - '0';
        if (value > (limit - d) / 10) source_error(lex->start, "integer literal is out of range");
        value = value * 10 + d;
    }
    next(lex);
    if (!negative) return (int64_t)value;
    return value == (uint64_t)INT64_MAX + 1 ? INT64_MIN : -(int64_t)value;
}

static uint64_t decimal(Lexer *lex, bool negative) {
    size_t length = 0;
    for (size_t i = 0; i < lex->length; ++i) {
        char byte = lex->text[i];
        if (byte == '_') {
            if (i == 0 || i + 1 == lex->length || !digit(lex->text[i - 1]) || !digit(lex->text[i + 1]))
                source_error(lex->start, "invalid decimal separator");
        } else {
            if (!digit(byte) && byte != '.') source_error(lex->start, "invalid decimal literal");
            lex->text[length++] = byte;
        }
    }
    lex->text[length] = '\0';
    char *end;
    double value = strtod(lex->text, &end);
    if (end != lex->text + length) source_error(lex->start, "invalid decimal literal");
    if (negative) value = -value;
    uint64_t bits;
    memcpy(&bits, &value, sizeof(bits));
    next(lex);
    return bits;
}

static uint32_t character(Lexer *lex) {
    const unsigned char *bytes = (const unsigned char *)lex->text;
    if (lex->length == 0) source_error(lex->start, "expected one Unicode scalar");
    unsigned lead = bytes[0];
    size_t length = lead < 0x80 ? 1 : lead < 0xe0 ? 2 : lead < 0xf0 ? 3 : 4;
    if (length != lex->length || (lead >= 0x80 && (lead < 0xc2 || lead > 0xf4)))
        source_error(lex->start, "expected one Unicode scalar");
    static const unsigned masks[] = {0, 0x7f, 0x1f, 0x0f, 0x07};
    static const uint32_t minima[] = {0, 0, 0x80, 0x800, 0x10000};
    uint32_t scalar = lead & masks[length];
    for (size_t i = 1; i < length; ++i) {
        if ((bytes[i] & 0xc0) != 0x80) source_error(lex->start, "invalid character encoding");
        scalar = (scalar << 6) | (bytes[i] & 0x3f);
    }
    if (scalar < minima[length] || scalar > 0x10ffff || (scalar >= 0xd800 && scalar <= 0xdfff))
        source_error(lex->start, "invalid Unicode scalar");
    next(lex);
    return scalar;
}

static Value literal(Lexer *lex, bool negative) {
    if (lex->token == INTEGER) return immediate(INT, integer(lex, negative));
    if (lex->token == DECIMAL) return (Value){.type = FLOAT, .bits = decimal(lex, negative)};
    if (!negative) {
        if (lex->token == CHARACTER) return (Value){.type = CHAR, .bits = character(lex)};
        if (accept_word(lex, "true")) return immediate(BOOL, 1);
        if (accept_word(lex, "false")) return immediate(BOOL, 0);
    }
    source_error(lex->start, "expected a scalar literal");
}

static Value string_value(Parser *parser, Position location, uint32_t end,
                          const char *bytes, size_t length) {
    Value result = temp(parser, STR);
    fprintf(parser->instructions, "  at %zu:%" PRIu32 ":%" PRIu32 " string %zu -",
            parser->lex->module, location.offset, end, result.index);
    for (size_t i = 0; i < length; ++i)
        fprintf(parser->instructions, "%02x", (unsigned char)bytes[i]);
    fputc('\n', parser->instructions);
    return result;
}

static void format_push(Parser *parser, Position location, Value pieces, Value text) {
    at(parser, location, "call");
    fprintf(parser->instructions, " _ str_vec_push %%%zu ", pieces.index);
    operand(parser->instructions, text);
    fputc('\n', parser->instructions);
}

static Value formatted_argument(Parser *parser, Position location, bool require_template) {
    Lexer *lex = parser->lex;
    if (lex->token != STRING) {
        if (require_template) source_error(lex->start, "expected a literal format template");
        return expression(parser, 1);
    }
    /* The literal can be an ordinary expression. Only a following comma
     * selects formatting, in which case the retained bytes are the format. */
    Position start = lex->start;
    size_t length = lex->length;
    char *format = malloc(length ? length : 1);
    if (!format) io_error();
    if (length) memcpy(format, lex->text, length);
    next(lex);
    bool arguments = lex->token == ',';
    if (!require_template && !arguments) {
        free(format);
        seek_lexer(lex, start);
        return expression(parser, 1);
    }
    Value pieces = {0};
    if (arguments) {
        pieces = temp(parser, FORMAT_VECTOR);
        at(parser, location, "call");
        fprintf(parser->instructions, " %zu str_vec_new\n", pieces.index);
    }
    size_t begin = 0, write = 0;
    for (size_t i = 0; i < length; ++i) {
        char byte = format[i];
        if (byte == '{' || byte == '}') {
            if (i + 1 == length) source_error(start, "unclosed format brace");
            if (format[i + 1] == byte) {
                format[write++] = byte;
                ++i;
                continue;
            }
            if (byte != '{' || format[i + 1] != '}')
                source_error(start, "expected '{}' in format literal");
            if (!arguments) source_error(start, "missing format argument");
            if (write > begin)
                format_push(parser, location, pieces, string_value(parser, location,
                    lex->start.offset, format + begin, write - begin));
            expect(lex, ',', "missing format argument");
            Value argument = expression(parser, 1);
            if (argument.type != INT && argument.type != BOOL && argument.type != STR)
                source_error(start, "format argument must have tissue int, bool, or str");
            Value display = temp(parser, STR);
            at(parser, location, "call");
            fprintf(parser->instructions, " %zu display ", display.index);
            operand(parser->instructions, argument);
            fputc('\n', parser->instructions);
            format_push(parser, location, pieces, display);
            begin = write;
            ++i;
        } else {
            format[write++] = byte;
        }
    }
    if (!arguments) {
        Value result = string_value(parser, location, lex->start.offset, format, write);
        free(format);
        return result;
    }
    if (write > begin)
        format_push(parser, location, pieces, string_value(parser, location,
            lex->start.offset, format + begin, write - begin));
    if (lex->token == ',') source_error(start, "too many format arguments");
    free(format);
    Value result = temp(parser, STR);
    at(parser, location, "call");
    fprintf(parser->instructions, " %zu format_join %%%zu\n", result.index, pieces.index);
    return result;
}

static Value named_value(Parser *parser, Position location, char *name) {
    Value result;
    if (parser->lex->token == '(') {
        result = call(parser, location, name);
    } else {
        const Local *item = find_local(parser, name);
        if (item) {
            if (referent(parser->locals.items[item->index]))
                source_error(location, "reference parameter requires dereference or explicit reborrow");
            result = load(parser, location, item->index);
        } else {
            const Fossil *fossil = find_fossil(parser->fossils, parser->lex->module, name);
            if (!fossil) {
                const Import *import = find_import(parser->module, name);
                if (import) {
                    fossil = find_fossil(parser->fossils, import->module, name);
                    if (fossil && !fossil->exposed) fossil = NULL;
                }
            }
            if (!fossil) source_error(location, "unknown local name or fossil");
            result = fossil->value.type == STR
                ? string_value(parser, location, parser->lex->start.offset, fossil->bytes, fossil->length)
                : fossil->value;
        }
    }
    return result;
}

static Value dereference(Parser *parser, Position location, Local place) {
    Value reference = load(parser, location, place.index);
    Value result = temp(parser, referent(reference.type));
    at(parser, location, "load_ref");
    fprintf(parser->instructions, " %zu ", result.index);
    operand(parser->instructions, reference);
    fputc('\n', parser->instructions);
    return result;
}

static Value atom(Parser *parser) {
    Lexer *lex = parser->lex;
    Position location = lex->start;
    if (lex->token == INTEGER || lex->token == DECIMAL || lex->token == CHARACTER ||
        word(lex, "true") || word(lex, "false")) return literal(lex, false);
    if (lex->token == STRING) {
        Value result = string_value(parser, location, lex->here.offset, lex->text, lex->length);
        next(lex);
        return result;
    }
    if (accept_word(lex, "match")) {
        bool live;
        Value result = scalar_match(parser, location, &live, true);
        if (!live) source_error(location, "seed match expression requires a reachable value");
        return result;
    }
    if (accept(lex, '(')) {
        Value result = expression(parser, 1);
        expect(lex, ')', "expected ')'");
        return result;
    }
    if (accept(lex, '*')) return dereference(parser, location, reference_parameter(parser, location));
    if (lex->token == '-' || lex->token == '!') {
        bool negate = lex->token == '-';
        next(lex);
        if (negate && (lex->token == INTEGER || lex->token == DECIMAL)) return literal(lex, true);
        Value inner = expression(parser, 7);
        enum tissue type = inner.type;
        if (negate ? (type != INT && type != FLOAT) : type != BOOL)
            source_error(location, "tissue mismatch for unary operator");
        Value result = temp(parser, type);
        at(parser, location, negate ? "neg" : "not");
        fprintf(parser->instructions, " %zu ", result.index);
        operand(parser->instructions, inner);
        fputc('\n', parser->instructions);
        return result;
    }
    if (accept_word(lex, "fmt")) {
        expect(lex, SCOPE, "expected '::' after fmt");
        if (!accept_word(lex, "format")) source_error(lex->start, "expected fmt::format");
        expect(lex, '(', "expected '(' after fmt::format");
        Value result = formatted_argument(parser, location, true);
        expect(lex, ')', "expected ')' after format arguments");
        return result;
    }
    if (accept_word(lex, "io")) {
        expect(lex, SCOPE, "expected '::' after io");
        char *name = identifier(lex);
        bool error = strcmp(name, "eprintln") == 0;
        if (!error && strcmp(name, "println") != 0) source_error(location, "unsupported io rite");
        expect(lex, '(', "expected '(' for io output");
        Value value = expression(parser, 1);
        expect(lex, ')', "expected ')' after argument");
        if (error) require_type(value, STR, location);
        else if (value.type == VOID) source_error(location, "io argument must have a value");
        at(parser, location, "call");
        fprintf(parser->instructions, " _ %s ", name);
        operand(parser->instructions, value);
        fputc('\n', parser->instructions);
        free(name);
        return immediate(VOID, 0);
    }
    char *name = identifier(lex);
    Value result = named_value(parser, location, name);
    free(name);
    return result;
}

static Value logical(Parser *parser, Position location, Value left, int op, unsigned priority) {
    size_t result = slot(&parser->locals, BOOL);
    Branch edges = branch(parser, left, location);
    patch(parser, op == AND ? edges.yes : edges.no, parser->blocks);
    begin_block(parser);
    Value right = expression(parser, priority + 1);
    require_type(right, BOOL, location);
    store(parser, location, result, right);
    off_t join = jump_hole(parser);
    patch(parser, op == AND ? edges.no : edges.yes, parser->blocks);
    begin_block(parser);
    store(parser, location, result, immediate(BOOL, op == OR));
    jump(parser, parser->blocks);
    patch(parser, join, parser->blocks);
    begin_block(parser);
    return load(parser, location, result);
}

static Value expression_rest(Parser *parser, Value left, unsigned minimum) {
    static const struct { int token; unsigned priority; const char *name; } operators[] = {
        {OR, 1, NULL}, {AND, 2, NULL}, {EQ, 3, "eq"}, {NE, 3, "ne"},
        {'<', 4, "lt"}, {LE, 4, "le"}, {'>', 4, "gt"}, {GE, 4, "ge"},
        {'+', 5, "add"}, {'-', 5, "sub"}, {CONCAT, 5, NULL},
        {'*', 6, "mul"}, {'/', 6, "div"}, {'%', 6, "rem"}
    };
    while (true) {
        size_t index = 0;
        while (index < sizeof(operators) / sizeof(*operators) &&
               operators[index].token != parser->lex->token) ++index;
        if (index == sizeof(operators) / sizeof(*operators) || operators[index].priority < minimum) break;
        Position location = parser->lex->start;
        int op = parser->lex->token;
        unsigned priority = operators[index].priority;
        next(parser->lex);
        if (op == AND || op == OR) {
            left = logical(parser, location, left, op, priority);
            continue;
        }
        Value right = expression(parser, priority + 1);
        enum tissue input = op == CONCAT ? STR : left.type;
        if (input == VOID) source_error(location, "operator requires a value");
        if (op != CONCAT && priority > 3 && input != INT && input != FLOAT &&
            !(priority == 4 && input == CHAR))
            source_error(location, "tissue mismatch for binary operator");
        require_type(left, input, location);
        require_type(right, input, location);
        if (op == CONCAT) {
            Value result = temp(parser, STR);
            at(parser, location, "call");
            fprintf(parser->instructions, " %zu str_concat ", result.index);
            operand(parser->instructions, left);
            fputc(' ', parser->instructions);
            operand(parser->instructions, right);
            fputc('\n', parser->instructions);
            left = result;
        } else {
            left = binary(parser, location, operators[index].name, priority <= 4 ? BOOL : input, left, right);
        }
    }
    return left;
}

static Value expression(Parser *parser, unsigned minimum) {
    enter(parser);
    Value left = atom(parser);
    Value result = expression_rest(parser, left, minimum);
    --parser->depth;
    return result;
}

static bool block(Parser *parser, Value *tail);

static void conditional(Parser *parser, Position location, bool *live) {
    Value condition = expression(parser, 1);
    Branch edges = branch(parser, condition, location);
    patch(parser, edges.yes, parser->blocks);
    begin_block(parser);
    bool yes_live = block(parser, NULL);
    off_t yes_join = yes_live ? jump_hole(parser) : -1;
    bool no_live = true;
    patch(parser, edges.no, parser->blocks);
    if (accept_word(parser->lex, "else")) {
        begin_block(parser);
        if (accept_word(parser->lex, "if")) {
            enter(parser);
            conditional(parser, location, &no_live);
            --parser->depth;
        } else {
            no_live = block(parser, NULL);
        }
        if (no_live) jump(parser, parser->blocks);
    }
    *live = yes_live || no_live;
    if (yes_live) patch(parser, yes_join, parser->blocks);
    if (*live) begin_block(parser);
}

static void loop(Parser *parser, Position location, bool range) {
    Lexer *lex = parser->lex;
    size_t scope = parser->active.count;
    size_t counter = 0, limit = 0;
    if (range) {
        char *name = identifier(lex);
        if (!accept_word(lex, "in")) source_error(lex->start, "expected 'in' in range loop");
        Value start = expression(parser, 1);
        expect(lex, RANGE, "expected '..' in range loop");
        Value end = expression(parser, 1);
        require_type(start, INT, location);
        require_type(end, INT, location);
        counter = bind(parser, name, INT, false);
        limit = slot(&parser->locals, INT);
        store(parser, location, counter, start);
        store(parser, location, limit, end);
    }
    size_t check = parser->blocks;
    jump(parser, check);
    begin_block(parser);
    Value condition;
    if (range) {
        Value value = load(parser, location, counter);
        Value end = load(parser, location, limit);
        condition = binary(parser, location, "lt", BOOL, value, end);
    } else {
        condition = expression(parser, 1);
    }
    Branch edges = branch(parser, condition, location);
    patch(parser, edges.yes, parser->blocks);
    begin_block(parser);
    Loop active = {.parent = parser->loop, .check = check, .range = range};
    parser->loop = &active;
    bool live = block(parser, NULL);
    parser->loop = active.parent;
    if (range && (live || active.continues.count)) {
        if (live) jump(parser, parser->blocks);
        patch_jumps(parser, &active.continues);
        begin_block(parser);
        Value value = load(parser, location, counter);
        Value incremented = binary(parser, location, "add", INT, value, immediate(INT, 1));
        store(parser, location, counter, incremented);
        jump(parser, check);
    } else if (live) {
        jump(parser, check);
    }
    end_scope(parser, scope);
    patch(parser, edges.no, parser->blocks);
    patch_jumps(parser, &active.breaks);
    begin_block(parser);
}

static void return_value(Parser *parser, Position location, Value value) {
    require_type(value, parser->rite->result, location);
    fputs("  return", parser->instructions);
    if (value.type != VOID) {
        fputc(' ', parser->instructions);
        operand(parser->instructions, value);
    }
    fputc('\n', parser->instructions);
}

static void panic_terminator(Parser *parser, Position location) {
    Lexer *lex = parser->lex;
    expect(lex, '(', "expected '(' after panic");
    Value message = formatted_argument(parser, location, false);
    require_type(message, STR, location);
    expect(lex, ')', "expected ')' after panic message");
    fputs("  panic ", parser->instructions);
    operand(parser->instructions, message);
    fputc('\n', parser->instructions);
}

typedef struct { int64_t key; size_t target; Position pattern; } MatchCase;

static int compare_cases(const void *left, const void *right) {
    int64_t first = ((const MatchCase *)left)->key, second = ((const MatchCase *)right)->key;
    return (first > second) - (first < second);
}

static bool match_arm(Parser *parser, Value *result) {
    Lexer *lex = parser->lex;
    Position location = lex->start;
    if (lex->token == '{') return block(parser, result);
    if (accept_word(lex, "return")) {
        return_value(parser, location, expression(parser, 1));
        return false;
    }
    if (accept_word(lex, "panic")) {
        panic_terminator(parser, location);
        return false;
    }
    *result = expression(parser, 1);
    return true;
}

static Value scalar_match(Parser *parser, Position location, bool *live, bool value_context) {
    enter(parser);
    Lexer *lex = parser->lex;
    Value input = expression(parser, 1);
    if (input.type != INT && input.type != BOOL)
        source_error(location, "seed match requires an int or bool scrutinee");
    expect(lex, '{', "expected '{' after match scrutinee");

    /* Put the switch after the arm bodies. Only case keys and block IDs
     * stay in memory. Arm instructions go directly into the rite spool. */
    off_t dispatch = jump_hole(parser);
    MatchCase *cases = NULL;
    size_t count = 0, capacity = 0, fallback = SIZE_MAX, output = 0;
    enum tissue result_type = VOID;
    unsigned boolean_cases = 0;
    Fixups exits = {0};
    while (lex->token != '}') {
        Position pattern = lex->start;
        if (fallback != SIZE_MAX) source_error(pattern, "unreachable match arm");
        char *binding = NULL;
        if (accept_word(lex, "_")) {
            fallback = parser->blocks;
        } else if (lex->token == IDENT && !word(lex, "true") && !word(lex, "false")) {
            binding = identifier(lex);
            fallback = parser->blocks;
        } else {
            bool negative = accept(lex, '-');
            Value key = literal(lex, negative);
            require_type(key, input.type, pattern);
            if (input.type == BOOL) {
                unsigned bit = 1u << key.integer;
                if (boolean_cases & bit) source_error(pattern, "duplicate match pattern");
                boolean_cases |= bit;
                if (boolean_cases == 3) fallback = parser->blocks;
            }
            if (fallback == SIZE_MAX) {
                if (count == capacity) cases = grow(cases, &capacity, sizeof(*cases), 8);
                cases[count++] = (MatchCase){key.integer, parser->blocks, pattern};
            }
        }
        expect(lex, FAT_ARROW, "expected '=>' after match pattern");
        begin_block(parser);
        size_t scope = parser->active.count;
        if (binding) store(parser, pattern, bind(parser, binding, input.type, false), input);
        Value value = immediate(VOID, 0);
        if (match_arm(parser, &value)) {
            if (value_context) {
                if (!exits.count) {
                    result_type = value.type;
                    if (result_type != VOID) output = slot(&parser->locals, result_type);
                } else {
                    require_type(value, result_type, pattern);
                }
                if (result_type != VOID) store(parser, pattern, output, value);
            }
            defer_jump(parser, &exits);
        }
        end_scope(parser, scope);
        expect(lex, ',', "expected ',' after match arm");
    }
    expect(lex, '}', "expected '}' after match arms");
    if (fallback == SIZE_MAX) source_error(location, "match is not exhaustive");
    if (count > 1) qsort(cases, count, sizeof(*cases), compare_cases);
    for (size_t i = 1; i < count; ++i) {
        if (cases[i - 1].key == cases[i].key) source_error(cases[i].pattern, "duplicate match pattern");
    }

    patch(parser, dispatch, parser->blocks);
    begin_block(parser);
    fputs("  switch ", parser->instructions);
    operand(parser->instructions, input);
    fprintf(parser->instructions, " %zu", fallback);
    for (size_t i = 0; i < count; ++i)
        fprintf(parser->instructions, " %" PRId64 " %zu", cases[i].key, cases[i].target);
    fputc('\n', parser->instructions);
    free(cases);
    *live = exits.count != 0;
    patch_jumps(parser, &exits);
    if (*live) begin_block(parser);
    --parser->depth;
    return result_type == VOID ? immediate(VOID, 0) : load(parser, location, output);
}

static bool expression_statement(Parser *parser, Value value, Value *tail) {
    if (tail && parser->lex->token == '}') {
        *tail = value;
    } else {
        expect(parser->lex, ';', "expected ';' after expression");
    }
    return true;
}

static bool statement(Parser *parser, Value *tail) {
    Lexer *lex = parser->lex;
    Position location = lex->start;
    if (accept_word(lex, "vessel")) {
        bool mutable = accept_word(lex, "mut");
        char *name = identifier(lex);
        enum tissue declared = accept(lex, ':') ? parse_tissue(lex, false) : VOID;
        expect(lex, '=', "expected an initialized vessel");
        Value value = expression(parser, 1);
        if (value.type == VOID) source_error(location, "vessel initializer must have a value");
        if (declared != VOID) require_type(value, declared, location);
        store(parser, location, bind(parser, name, value.type, mutable), value);
    } else if (accept_word(lex, "return")) {
        Value value = lex->token == ';' ? immediate(VOID, 0) : expression(parser, 1);
        expect(lex, ';', "expected ';' after return");
        return_value(parser, location, value);
        return false;
    } else if (accept_word(lex, "if")) {
        bool live;
        conditional(parser, location, &live);
        return live;
    } else if (accept_word(lex, "match")) {
        bool live;
        Value result = scalar_match(parser, location, &live, tail != NULL);
        if (!accept(lex, ';') && live && tail && lex->token == '}') *tail = result;
        return live;
    } else if (accept_word(lex, "while")) {
        loop(parser, location, false);
        return true;
    } else if (accept_word(lex, "for")) {
        loop(parser, location, true);
        return true;
    } else if (word(lex, "break") || word(lex, "continue")) {
        bool breaking = word(lex, "break");
        next(lex);
        expect(lex, ';', "expected ';' after loop control");
        Loop *active = parser->loop;
        if (!active) source_error(location, "loop control outside a loop");
        if (breaking) defer_jump(parser, &active->breaks);
        else if (active->range) defer_jump(parser, &active->continues);
        else jump(parser, active->check);
        return false;
    } else if (accept_word(lex, "panic")) {
        panic_terminator(parser, location);
        if (!tail || lex->token != '}') expect(lex, ';', "expected ';' after panic");
        return false;
    } else if (lex->token == '{') {
        return block(parser, NULL);
    } else if (accept(lex, '*')) {
        Local place = reference_parameter(parser, location);
        if (!accept(lex, '=')) {
            Value value = dereference(parser, location, place);
            return expression_statement(parser, expression_rest(parser, value, 1), tail);
        } else {
            Value value = expression(parser, 1);
            require_type(value, referent(parser->locals.items[place.index]), location);
            Value reference = load(parser, location, place.index);
            at(parser, location, "store_ref ");
            operand(parser->instructions, reference);
            fputc(' ', parser->instructions);
            operand(parser->instructions, value);
            fputc('\n', parser->instructions);
        }
    } else if (lex->token == IDENT && !word(lex, "io") && !word(lex, "fmt") &&
               !word(lex, "true") && !word(lex, "false")) {
        char *name = identifier(lex);
        if (accept(lex, '=')) {
            Local target = local(parser, name, location);
            if (!target.mutable) source_error(location, "assignment to an immutable vessel");
            Value value = expression(parser, 1);
            require_type(value, parser->locals.items[target.index], location);
            store(parser, location, target.index, value);
            free(name);
        } else {
            Value value = named_value(parser, location, name);
            free(name);
            return expression_statement(parser, expression_rest(parser, value, 1), tail);
        }
    } else {
        return expression_statement(parser, expression(parser, 1), tail);
    }
    expect(lex, ';', "expected ';' after statement");
    return true;
}

static bool block(Parser *parser, Value *tail) {
    enter(parser);
    Lexer *lex = parser->lex;
    size_t mark = parser->active.count;
    expect(lex, '{', "expected '{'");
    bool live = true;
    while (lex->token != '}') {
        if (!live) source_error(lex->start, "unreachable statement in source seed");
        live = statement(parser, tail);
    }
    next(lex);
    end_scope(parser, mark);
    --parser->depth;
    return live;
}

static void copy_stream(FILE *input, FILE *output) {
    char buffer[8192];
    size_t length;
    while ((length = fread(buffer, 1, sizeof(buffer), input)) != 0) {
        if (fwrite(buffer, 1, length, output) != length) io_error();
    }
    if (ferror(input)) io_error();
}

static void write_slots(FILE *out, const char *header, Slots slots) {
    fputs(header, out);
    for (size_t i = 0; i < slots.count; ++i) fprintf(out, " %s", tissue_name[slots.items[i]]);
    fputc('\n', out);
}

static void lower_rite(Parser *parser, const Rite *rite, FILE *out) {
    parser->rite = rite;
    parser->blocks = parser->locals.count = parser->temps.count = 0;
    if (fflush(parser->instructions) != 0 || ftruncate(fileno(parser->instructions), 0) != 0 ||
        fseeko(parser->instructions, 0, SEEK_SET) != 0) io_error();
    for (size_t i = 0; i < rite->count; ++i) {
        char *name = strdup(rite->params[i].name);
        if (!name) io_error();
        bind(parser, name, rite->params[i].type, false);
    }
    begin_block(parser);
    if (rite->external) {
        fputs("  extern\n", parser->instructions);
    } else {
        seek_lexer(parser->lex, rite->body);
        if (block(parser, NULL)) {
            if (rite->result != VOID) source_error(rite->declaration, "rite can finish without a result");
            fputs("  return\n", parser->instructions);
        }
    }
    end_scope(parser, 0);
    fprintf(out, "rite %zu %zu %s %zu:%" PRIu32 ":%" PRIu32 "%s\nname ",
            rite->symbol, rite->count, tissue_name[rite->result], rite->module, rite->declaration.offset,
            rite->external ? rite->declaration.offset : parser->lex->start.offset,
            rite->exported ? " c_export" : "");
    if (rite->module && !rite->external && !rite->exported) fprintf(out, "%s::", parser->module->name);
    fprintf(out, "%s\n", rite->name);
    write_slots(out, "locals", parser->locals);
    write_slots(out, "temps", parser->temps);
    if (fseeko(parser->instructions, 0, SEEK_SET) != 0) io_error();
    copy_stream(parser->instructions, out);
    fputs("end\n", out);
}

/* The only whole-file in-memory state is the signature index. Body slots
 * and token storage are reused across rites, and pipes replay from disk. */
FILE *bootstrap_lower_source(FILE *source) {
    FILE *input = source;
    off_t base = ftello(source);
    if (base < 0) {
        clearerr(source);
        input = tmpfile();
        if (!input) io_error();
        copy_stream(source, input);
        base = 0;
    }
    FILE *instructions = tmpfile(), *mir = tmpfile();
    if (!instructions || !mir) io_error();
    Lexer lex = {0};
    Rites rites = {0};
    Fossils fossils = {0};
    Modules modules = {.directory = getenv("NECROSIS_BOOTSTRAP_MODULE_DIR")};
    module_index(&modules, "source");
    Position root_end = {0};
    for (size_t i = 0; i < modules.count; ++i) {
        lex.input = i ? open_module(&modules, i) : input;
        lex.base = i ? 0 : base;
        lex.module = i;
        source_label = modules.items[i].name;
        seek_lexer(&lex, (Position){0, 1, 1});
        index_rites(&lex, &modules, &rites, &fossils);
        if (i) fclose(lex.input);
        else root_end = lex.start;
    }
    check_index(&modules, &rites, &fossils, root_end);
    Parser parser = {.lex = &lex, .rites = &rites, .fossils = &fossils, .instructions = instructions};
    fputs("mir 1\n", mir);
    size_t rite_index = 0;
    for (size_t i = 0; i < modules.count; ++i) {
        if (rite_index == rites.count || rites.items[rite_index].module != i) continue;
        lex.input = i ? open_module(&modules, i) : input;
        lex.base = i ? 0 : base;
        lex.module = i;
        parser.module = &modules.items[i];
        source_label = parser.module->name;
        do {
            lower_rite(&parser, &rites.items[rite_index++], mir);
        } while (rite_index < rites.count && rites.items[rite_index].module == i);
        if (i) fclose(lex.input);
    }
    source_label = "source";
    for (size_t i = 0; i < modules.count; ++i) {
        Module *module = &modules.items[i];
        for (size_t j = 0; j < module->count; ++j) free(module->imports[j].name);
        free(module->imports);
        if (i) free(module->name);
    }
    free(modules.items);
    for (size_t i = 0; i < rites.count; ++i) {
        Rite *rite = &rites.items[i];
        for (size_t p = 0; p < rite->count; ++p) free(rite->params[p].name);
        free(rite->params);
        free(rite->name);
    }
    for (size_t i = 0; i < fossils.count; ++i) {
        free(fossils.items[i].name);
        free(fossils.items[i].bytes);
    }
    free(fossils.items);
    free(rites.items);
    free(parser.active.items);
    free(parser.loans.items);
    free(parser.locals.items);
    free(parser.temps.items);
    free(lex.text);
    if (input != source) fclose(input);
    fclose(instructions);
    if (ferror(mir) || fseeko(mir, 0, SEEK_SET) != 0) io_error();
    return mir;
}

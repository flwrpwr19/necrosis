/* A source seed for the scalar subset. Signatures are indexed before bodies
 * are lowered so forward calls and recursion use the same checked MIR path. */
#define _POSIX_C_SOURCE 200809L
#include <inttypes.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

enum token {
    END = 0, IDENT = 256, INTEGER, STRING, ARROW, SCOPE, RANGE,
    EQ, NE, LE, GE, AND, OR, CONCAT
};
enum tissue { VOID, INT, BOOL, STR };
static const char *const tissue_name[] = {"void", "int", "bool", "str"};

typedef struct { uint32_t offset, line, column; } Position;

typedef struct {
    FILE *input;
    off_t base;
    Position here, start;
    int byte, token;
    char *text;
    size_t length, capacity;
} Lexer;

static _Noreturn void source_error(Position at, const char *message) {
    fprintf(stderr, "source:%" PRIu32 ":%" PRIu32 ": %s\n", at.line, at.column, message);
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
        case '"': case '\\': return byte;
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
        append(lex, 0);
        --lex->length;
        return;
    }
    advance(lex);
    if (byte == '"') {
        while (lex->byte != '"') {
            if (lex->byte == EOF || lex->byte == '\n' || lex->byte == 0)
                source_error(lex->start, "unterminated string literal");
            int value = lex->byte;
            if (value == '\\') {
                advance(lex);
                value = escaped(lex);
            }
            append(lex, value);
            advance(lex);
        }
        advance(lex);
        lex->token = STRING;
        return;
    }
    static const struct { int first, second, token; } pairs[] = {
        {'-', '>', ARROW}, {':', ':', SCOPE}, {'.', '.', RANGE},
        {'=', '=', EQ}, {'!', '=', NE}, {'<', '=', LE}, {'>', '=', GE},
        {'&', '&', AND}, {'|', '|', OR}, {'+', '+', CONCAT}
    };
    for (size_t i = 0; i < sizeof(pairs) / sizeof(*pairs); ++i) {
        if (byte == pairs[i].first && lex->byte == pairs[i].second) {
            lex->token = pairs[i].token;
            advance(lex);
            return;
        }
    }
    if (byte <= 0 || !strchr("(){};,:=+-*%!<>", byte))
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
        "extern", "panic", "io", "break", "continue", "match"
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
    for (enum tissue type = allow_void ? VOID : INT; type <= STR; ++type) {
        if (accept_word(lex, tissue_name[type])) return type;
    }
    source_error(lex->start, "expected a supported tissue");
}

typedef struct { char *name; enum tissue type; } Parameter;
typedef struct {
    char *name;
    size_t symbol;
    enum tissue result;
    Parameter *params;
    size_t count;
    Position declaration, body;
    bool external, exported;
} Rite;
typedef struct { Rite *items; size_t count, capacity; } Rites;

static int compare_rites(const void *left, const void *right) {
    return strcmp(((const Rite *)left)->name, ((const Rite *)right)->name);
}

static void index_rites(Lexer *lex, Rites *rites) {
    while (accept_word(lex, "graft")) {
        if (!accept_word(lex, "std") || !accept(lex, SCOPE) || !accept_word(lex, "io"))
            source_error(lex->start, "the source seed supports only graft std::io");
        expect(lex, ';', "expected ';' after graft");
    }
    while (lex->token != END) {
        Rite rite = {.symbol = rites->count, .declaration = lex->start};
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
                enum tissue type = parse_tissue(lex, false);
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
        if (strcmp(rite.name, "main") == 0 &&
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
    if (!rites->count) source_error(lex->start, "expected at least one rite");
    qsort(rites->items, rites->count, sizeof(*rites->items), compare_rites);
    for (size_t i = 1; i < rites->count; ++i) {
        if (strcmp(rites->items[i-1].name, rites->items[i].name) == 0)
            source_error(rites->items[i].declaration, "duplicate rite name");
    }
}

typedef struct { enum tissue *items; size_t count, capacity; } Slots;
typedef struct { char *name; size_t index; bool mutable; } Local;
typedef struct { Local *items; size_t count, capacity; } Locals;
typedef struct { enum tissue type; bool temporary; union { size_t index; int64_t integer; }; } Value;

typedef struct { off_t *items; size_t count, capacity; } Fixups;
typedef struct Loop {
    struct Loop *parent;
    Fixups breaks, continues;
    size_t check;
    bool range;
} Loop;

typedef struct {
    Lexer *lex;
    const Rites *rites;
    const Rite *rite;
    FILE *instructions;
    Slots locals, temps;
    Locals active;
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

static Local local(Parser *parser, const char *name, Position at) {
    for (size_t i = parser->active.count; i > 0; --i) {
        Local item = parser->active.items[i - 1];
        if (strcmp(item.name, name) == 0) return item;
    }
    source_error(at, "unknown local name");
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
    else fprintf(out, "%" PRId64, value.integer);
}

static void at(Parser *parser, Position location, const char *op) {
    fprintf(parser->instructions, "  at 0:%" PRIu32 ":%" PRIu32 " %s",
            location.offset, parser->lex->start.offset, op);
}

static void store(Parser *parser, Position location, size_t index, Value value) {
    at(parser, location, "store");
    fprintf(parser->instructions, " %zu ", index);
    operand(parser->instructions, value);
    fputc('\n', parser->instructions);
}

static Value load(Parser *parser, Position location, size_t index) {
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

static Value call(Parser *parser, Position location, const char *name, bool builtin) {
    Lexer *lex = parser->lex;
    const Rite *rite = NULL;
    if (builtin) {
        if (strcmp(name, "println") != 0 && strcmp(name, "eprintln") != 0)
            source_error(location, "unsupported io rite");
    } else {
        Rite key = {.name = (char *)name};
        rite = bsearch(&key, parser->rites->items, parser->rites->count, sizeof(key), compare_rites);
        if (!rite) source_error(location, "unknown rite");
    }
    expect(lex, '(', "expected '(' for a call");
    size_t count = rite ? rite->count : 1;
    if (count > SIZE_MAX / sizeof(Value)) io_error();
    Value *arguments = count ? malloc(count * sizeof(*arguments)) : NULL;
    if (count && !arguments) io_error();
    for (size_t i = 0; i < count; ++i) {
        if (i) expect(lex, ',', "expected ',' between arguments");
        if (lex->token == ')') source_error(lex->start, "too few arguments");
        arguments[i] = expression(parser, 1);
        if (rite) require_type(arguments[i], rite->params[i].type, location);
        else if (arguments[i].type == VOID) source_error(location, "io argument must have a value");
        else if (strcmp(name, "eprintln") == 0) require_type(arguments[i], STR, location);
    }
    if (count) accept(lex, ',');
    expect(lex, ')', "expected ')' after arguments");
    Value result = !rite || rite->result == VOID ? immediate(VOID, 0) : temp(parser, rite->result);
    at(parser, location, "call");
    if (result.type == VOID) fputs(" _ ", parser->instructions);
    else fprintf(parser->instructions, " %zu ", result.index);
    if (rite) fprintf(parser->instructions, "@%zu", rite->symbol);
    else fputs(name, parser->instructions);
    for (size_t i = 0; i < count; ++i) {
        fputc(' ', parser->instructions);
        operand(parser->instructions, arguments[i]);
    }
    fputc('\n', parser->instructions);
    free(arguments);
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

static Value atom(Parser *parser) {
    Lexer *lex = parser->lex;
    Position location = lex->start;
    if (lex->token == INTEGER) return immediate(INT, integer(lex, false));
    if (accept_word(lex, "true")) return immediate(BOOL, 1);
    if (accept_word(lex, "false")) return immediate(BOOL, 0);
    if (lex->token == STRING) {
        Value result = temp(parser, STR);
        fprintf(parser->instructions, "  at 0:%" PRIu32 ":%" PRIu32 " string %zu -",
                location.offset, lex->here.offset, result.index);
        for (size_t i = 0; i < lex->length; ++i)
            fprintf(parser->instructions, "%02x", (unsigned char)lex->text[i]);
        fputc('\n', parser->instructions);
        next(lex);
        return result;
    }
    if (accept(lex, '(')) {
        Value result = expression(parser, 1);
        expect(lex, ')', "expected ')'");
        return result;
    }
    if (lex->token == '-' || lex->token == '!') {
        bool negate = lex->token == '-';
        next(lex);
        if (negate && lex->token == INTEGER) return immediate(INT, integer(lex, true));
        Value inner = expression(parser, 7);
        enum tissue type = negate ? INT : BOOL;
        require_type(inner, type, location);
        Value result = temp(parser, type);
        at(parser, location, negate ? "neg" : "not");
        fprintf(parser->instructions, " %zu ", result.index);
        operand(parser->instructions, inner);
        fputc('\n', parser->instructions);
        return result;
    }
    if (accept_word(lex, "io")) {
        expect(lex, SCOPE, "expected '::' after io");
        char *name = identifier(lex);
        Value result = call(parser, location, name, true);
        free(name);
        return result;
    }
    char *name = identifier(lex);
    Value result = lex->token == '(' ? call(parser, location, name, false)
                                    : load(parser, location, local(parser, name, location).index);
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

static Value expression(Parser *parser, unsigned minimum) {
    static const struct { int token; unsigned priority; const char *name; } operators[] = {
        {OR, 1, NULL}, {AND, 2, NULL}, {EQ, 3, "eq"}, {NE, 3, "ne"},
        {'<', 4, "lt"}, {LE, 4, "le"}, {'>', 4, "gt"}, {GE, 4, "ge"},
        {'+', 5, "add"}, {'-', 5, "sub"}, {CONCAT, 5, NULL},
        {'*', 6, "mul"}, {'/', 6, "div"}, {'%', 6, "rem"}
    };
    enter(parser);
    Value left = atom(parser);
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
        enum tissue input = op == CONCAT ? STR : (priority == 3 ? left.type : INT);
        if (input == VOID) source_error(location, "operator requires a value");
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
            left = binary(parser, location, operators[index].name, priority <= 4 ? BOOL : INT, left, right);
        }
    }
    --parser->depth;
    return left;
}

static bool block(Parser *parser);

static void conditional(Parser *parser, Position location, bool *live) {
    Value condition = expression(parser, 1);
    Branch edges = branch(parser, condition, location);
    patch(parser, edges.yes, parser->blocks);
    begin_block(parser);
    bool yes_live = block(parser);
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
            no_live = block(parser);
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
    bool live = block(parser);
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

static bool statement(Parser *parser) {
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
        require_type(value, parser->rite->result, location);
        fputs("  return", parser->instructions);
        if (value.type != VOID) {
            fputc(' ', parser->instructions);
            operand(parser->instructions, value);
        }
        fputc('\n', parser->instructions);
        expect(lex, ';', "expected ';' after return");
        return false;
    } else if (accept_word(lex, "if")) {
        bool live;
        conditional(parser, location, &live);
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
        expect(lex, '(', "expected '(' after panic");
        Value message = expression(parser, 1);
        require_type(message, STR, location);
        expect(lex, ')', "expected ')' after panic message");
        expect(lex, ';', "expected ';' after panic");
        fputs("  panic ", parser->instructions);
        operand(parser->instructions, message);
        fputc('\n', parser->instructions);
        return false;
    } else if (lex->token == '{') {
        return block(parser);
    } else if (word(lex, "io")) {
        (void)atom(parser);
    } else {
        char *name = identifier(lex);
        if (accept(lex, '=')) {
            Local target = local(parser, name, location);
            if (!target.mutable) source_error(location, "assignment to an immutable vessel");
            Value value = expression(parser, 1);
            require_type(value, parser->locals.items[target.index], location);
            store(parser, location, target.index, value);
        } else {
            (void)call(parser, location, name, false);
        }
        free(name);
    }
    expect(lex, ';', "expected ';' after statement");
    return true;
}

static bool block(Parser *parser) {
    enter(parser);
    Lexer *lex = parser->lex;
    size_t mark = parser->active.count;
    expect(lex, '{', "expected '{'");
    bool live = true;
    while (lex->token != '}') {
        if (!live) source_error(lex->start, "unreachable statement in source seed");
        live = statement(parser);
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
        if (block(parser)) {
            if (rite->result != VOID) source_error(rite->declaration, "rite can finish without a result");
            fputs("  return\n", parser->instructions);
        }
    }
    end_scope(parser, 0);
    fprintf(out, "rite %zu %zu %s 0:%" PRIu32 ":%" PRIu32 "%s\nname %s\n",
            rite->symbol, rite->count, tissue_name[rite->result], rite->declaration.offset,
            rite->external ? rite->declaration.offset : parser->lex->start.offset,
            rite->exported ? " c_export" : "", rite->name);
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
    Lexer lex = {.input = input, .base = base};
    seek_lexer(&lex, (Position){0, 1, 1});
    Rites rites = {0};
    index_rites(&lex, &rites);
    Parser parser = {.lex = &lex, .rites = &rites, .instructions = instructions};
    fputs("mir 1\n", mir);
    for (size_t i = 0; i < rites.count; ++i) lower_rite(&parser, &rites.items[i], mir);
    for (size_t i = 0; i < rites.count; ++i) {
        Rite *rite = &rites.items[i];
        for (size_t p = 0; p < rite->count; ++p) free(rite->params[p].name);
        free(rite->params);
        free(rite->name);
    }
    free(rites.items);
    free(parser.active.items);
    free(parser.locals.items);
    free(parser.temps.items);
    free(lex.text);
    if (input != source) fclose(input);
    fclose(instructions);
    if (ferror(mir) || fseeko(mir, 0, SEEK_SET) != 0) io_error();
    return mir;
}

# Necrosis Programming Language
## Complete Specification & Build Plan
### Version 0.1.0-alpha

---

## 1. Identity & Brand

**Name:** necrosis  
**Tagline:** *A language that only keeps what it needs.*  
**File extension:** `.nc`  
**Project config:** `Necrosis.toml`

### 1.1 Logo — Grid Rot

Nine squares in a 3×3 grid. Sizes decay diagonally from top-left (14px) to bottom-right (8px). Decayed squares fade to 25% opacity. The bottom-right square is necrotic red (#C1121F). Rounded corners proportional to square width.

### 1.2 Palette

| Name | Hex | Usage |
|------|-----|-------|
| charcoal | `#14120F` | primary mark, wordmark, UI chrome |
| necrotic red | `#C1121F` | accent, errors, lesions |
| ash | `#8A857E` | secondary text, metadata, borders |
| bone white | `#F4F1EA` | ground, page background |

### 1.3 Terminology

| Concept | Necrosis Term |
|---------|---------------|
| module | tome |
| function | rite |
| variable | vessel |
| constant | fossil |
| type | tissue |
| interface | graft |
| error / stack trace | lesion |
| compile | necrose |
| run / execute | biopsy |
| lint | autopsy |
| test | culture |
| package manager | debride |
| build artifact | cyst |
| documentation | pathology |

---

## 2. Language Design Goals

1. **Minimal surface area.** Small syntax. No hidden complexity.
2. **Explicit decay.** All resources have a visible lifecycle. Memory, handles, references — nothing is implicit.
3. **Static by default.** Compile-time safety over runtime flexibility.
4. **Fearless necrosis.** Dead code is aggressively removed. Unused variables are compile-time errors.
5. **Clinical error messages.** Every error reads like a pathology report.

---

## 3. Type System

### 3.1 Primitive Tissues

| Tissue | Description | Literal Example |
|--------|-------------|-----------------|
| `int` | Signed 64-bit integer | `42`, `-7` |
| `float` | 64-bit IEEE 754 | `3.14`, `-0.5` |
| `bool` | Boolean | `true`, `false` |
| `char` | Single Unicode scalar | `'a'`, `'🔥'` |
| `str` | UTF-8 string (immutable) | `"hello"` |
| `void` | Absence of value | — |
| `never` | Computation that never returns | — |

### 3.2 Compound Tissues

```necrosis
// Array — fixed-size, homogeneous
vessel nums: [int; 5] = [1, 2, 3, 4, 5];

// Slice — dynamic view into array
vessel view: &[int] = &nums[1..4];

// Tuple — fixed-size, heterogeneous
vessel pair: (int, str) = (42, "answer");

// Struct — named fields
tissue Point {
    x: float,
    y: float,
}

// Enum — tagged union
tissue Result {
    Ok(int),
    Err(str),
}

// Option — null safety built-in
tissue Option {
    Some(int),
    None,
}
```

### 3.3 Reference Tissues

```necrosis
vessel owned: ~str = ~"hello";      // owned (heap)
vessel borrowed: &str = &owned;     // immutable borrow
vessel mutable: &mut str = &mut owned; // mutable borrow
```

Borrow rules (enforced at compile time):
- Any number of immutable borrows OR exactly one mutable borrow
- Borrowed vessels cannot be moved or reassigned while borrowed
- Borrows cannot outlive the vessel they borrow from

### 3.4 Function Tissue

```necrosis
// Function type syntax
tissue BinaryOp = fn(int, int) -> int;
```

---

## 4. Syntax & Grammar

### 4.1 Tome (Module)

```necrosis
// math.nc

// Public export
expose rite add(a: int, b: int) -> int {
    return a + b;
}

// Private (default)
rite helper(n: int) -> int {
    return n * 2;
}

// Import from another tome
graft std::io;
graft std::fmt as f;

// Re-export
expose graft std::collections::Vec;
```

### 4.2 Rite (Function)

```necrosis
// Basic function
rite greet(name: str) -> void {
    io::println("Hello, " ++ name);
}

// Generic function
rite identity[T](value: T) -> T {
    return value;
}

// With constraints
rite max[T: Ord](a: T, b: T) -> T {
    if a > b { return a; }
    return b;
}

// Recursive
rite factorial(n: int) -> int {
    if n <= 1 { return 1; }
    return n * factorial(n - 1);
}
```

### 4.3 Vessel (Variable)

```necrosis
// Mutable vessel
vessel count: int = 0;
count = 5; // OK

// Immutable vessel (default)
vessel name: str = "necrosis";
// name = "other"; // ERROR: cannot mutate immutable vessel

// Type inference
vessel inferred = 42; // int, inferred

// Pattern destructuring
vessel (x, y) = point;

// Vessel must be initiated
vessel uninit: int;
// ERROR: vessel `uninit` was uninitiated
//         tissue death in scope `main`
//         prognosis: fatal
```

### 4.4 Fossil (Constant)

```necrosis
fossil PI: float = 3.14159;
fossil MAX_SIZE: int = 1024;
```

### 4.5 Control Flow

```necrosis
// If / else if / else
if score >= 90 {
    io::println("A");
} else if score >= 80 {
    io::println("B");
} else {
    io::println("C");
}

// Match (exhaustive)
match result {
    Ok(value) => io::println(value),
    Err(msg) => io::eprintln(msg),
}

// While
vessel i: int = 0;
while i < 10 {
    io::println(i);
    i = i + 1;
}

// For (iterator-based)
for num in nums {
    io::println(num);
}

// For with range
for i in 0..10 {
    io::println(i);
}

// For with inclusive range
for i in 0..=10 {
    io::println(i);
}

// Break / continue
for i in 0..100 {
    if i % 2 == 0 { continue; }
    if i > 20 { break; }
}

// Return early
rite find(nums: &[int], target: int) -> Option {
    for num in nums {
        if num == target {
            return Some(num);
        }
    }
    return None;
}
```

### 4.6 Comments

```necrosis
// Line comment

/*
 * Block comment
 */

/// Pathology doc comment (public API)
/// Computes the factorial of n
/// # Examples
/// ```
/// let result = factorial(5);
/// assert_eq(result, 120);
/// ```
rite factorial(n: int) -> int { }
```

---

## 5. Memory Model

### 5.1 Ownership

Every value has exactly one owner. When the owner goes out of scope, the value is deallocated.

```necrosis
rite consume(s: ~str) -> void {
    io::println(s); // s is valid here
} // s is deallocated here

rite main() -> void {
    vessel msg: ~str = ~"hello";
    consume(msg);
    // io::println(msg); // ERROR: vessel was moved
}
```

### 5.2 Copy vs Move

- Primitives (`int`, `float`, `bool`, `char`) implement `Copy` — passed by value, original remains valid
- Heap-allocated types (`~str`, `~Vec[T]`) are moved by default
- Custom tissues can derive `Copy` if all fields implement `Copy`

```necrosis
tissue Point {
    x: float,
    y: float,
}

derive Copy for Point;

rite main() -> void {
    vessel p1 = Point { x: 0.0, y: 0.0 };
    vessel p2 = p1; // Copy, not move
    io::println(p1.x); // OK
}
```

### 5.3 Lifetimes

Explicit lifetime annotations for complex borrow patterns:

```necrosis
// The returned reference lives as long as the input references
rite longest(a: &'a str, b: &'a str) -> &'a str {
    if a.len() > b.len() { return a; }
    return b;
}
```

Most lifetimes are inferred by the compiler (lifetime elision).

---

## 6. Graft (Traits / Interfaces)

```necrosis
// Define a graft
graft Drawable {
    rite draw(&self) -> void;
    rite bounds(&self) -> Rect;
}

// Implement a graft
impl Drawable for Point {
    rite draw(&self) -> void {
        io::println("Point at (" ++ self.x ++ ", " ++ self.y ++ ")");
    }

    rite bounds(&self) -> Rect {
        return Rect { x: self.x, y: self.y, w: 1.0, h: 1.0 };
    }
}

// Generic bounds
rite render[T: Drawable](item: &T) -> void {
    item.draw();
}

// Associated types
graft Iterator {
    tissue Item;
    rite next(&mut self) -> Option;
}
```

---

## 7. Error Handling

### 7.1 Result Tissue

```necrosis
rite divide(a: float, b: float) -> Result {
    if b == 0.0 {
        return Err("division by zero");
    }
    return Ok(a / b);
}

// Propagation with ?
rite compute() -> Result {
    vessel a = divide(10.0, 2.0)?; // Unwraps or returns Err early
    vessel b = divide(a, 3.0)?;
    return Ok(b);
}

// unwrap with default
vessel val = result.unwrap_or(0.0);

// match
match divide(10.0, 0.0) {
    Ok(v) => io::println(v),
    Err(e) => io::eprintln("Lesion: " ++ e),
}
```

### 7.2 Panic

```necrosis
// Unrecoverable error
if index >= arr.len() {
    panic("index out of bounds");
}

// Panic with formatting
panic("expected positive, got {}", value);
```

### 7.3 Lesion Format

All compiler errors follow the pathology report format:

```
ERROR [lesion: src/main.nc:42]
  tissue death in scope `main`
  cause: uninitialized vessel `count`
  onset at line 41
  prognosis: fatal

  reckoning:
    main.nc:42 → lib/core.nc:89 → lib/core.nc:203
```

---

## 8. Standard Library (std)

### 8.1 Core Modules

| Module | Purpose |
|--------|---------|
| `std::io` | Print, read, files |
| `std::fmt` | Formatting, display |
| `std::collections` | Vec, Map, Set, Queue |
| `std::str` | String operations |
| `std::mem` | Memory management |
| `std::ops` | Operator overloading |
| `std::cmp` | Comparison, ordering |
| `std::option` | Option type |
| `std::result` | Result type |
| `std::iter` | Iterator grafts |

### 8.2 Vec (Dynamic Array)

```necrosis
vessel nums: Vec[int] = Vec::new();
nums.push(1);
nums.push(2);
nums.push(3);

for n in &nums {
    io::println(n);
}

vessel first: Option = nums.get(0);
vessel last: Option = nums.pop();
```

### 8.3 Map (Hash Map)

```necrosis
vessel scores: Map[str, int] = Map::new();
scores.insert("alice", 100);
scores.insert("bob", 85);

match scores.get("alice") {
    Some(score) => io::println(score),
    None => io::println("not found"),
}
```

---

## 9. Toolchain Commands

```bash
# Create new project
necrosis new myproject       # or: necrosis genesis myproject

# Build
cd myproject
necrosis build               # compiles to `target/debug/cyst`
necrosis build --release     # optimized build

# Run
necrosis run                 # builds then executes
necrosis run --bin main      # specific binary

# Check (fast, no codegen)
necrosis check               # or: necrosis biopsy

# Test
necrosis test                # runs all cultures
necrosis test --lib          # library tests only

# Lint
necrosis lint                # or: necrosis autopsy

# Format
necrosis fmt                 # or: necrosis necrotize

# Documentation
necrosis doc                 # generates pathology report
necrosis doc --open          # opens in browser

# Dependencies
necrosis add serde           # add dependency
necrosis remove serde        # remove dependency
necrosis update              # update all deps

# Clean
necrosis clean               # removes target/ dir
```

---

## 10. Project Structure

```
myproject/
├── Necrosis.toml          # Project manifest
├── src/
│   ├── main.nc            # Entry point (binary)
│   ├── lib.nc             # Library root (optional)
│   └── utils/
│       └── math.nc        # Sub-module
├── tests/
│   └── integration.nc     # Integration cultures
├── examples/
│   └── demo.nc            # Usage examples
├── docs/
│   └── intro.md           # Custom pathology
└── target/
    └── debug/
        └── cyst           # Build artifact
```

### 10.1 Necrosis.toml

```toml
[project]
name = "myproject"
version = "0.1.0"
edition = "2024"
authors = ["Your Name <you@example.com>"]
description = "A brief description"
license = "MIT"

[dependencies]
serde = "1.0"
http = "0.2"

[dev-dependencies]
mock = "0.5"

[[bin]]
name = "cli"
path = "src/main.nc"
```

---

## 11. Compiler Architecture

### 11.1 Pipeline

```
Source (.nc)
    ↓
Lexer → Tokens
    ↓
Parser → AST (Abstract Syntax Tree)
    ↓
Name Resolution → Annotated AST
    ↓
Type Checker → Typed AST
    ↓
Borrow Checker → Verified AST
    ↓
MIR (Mid-level IR)
    ↓
Optimization Passes
    ↓
LLVM IR / Custom Backend
    ↓
Binary (cyst)
```

### 11.2 Phases

1. **Lexical Analysis** — Tokenize `.nc` source
2. **Parsing** — Build AST using recursive descent
3. **Name Resolution** — Resolve imports, scopes, symbols
4. **Type Checking** — Hindley-Milner inference + graft bounds
5. **Borrow Checking** — Ownership analysis, lifetime validation
6. **Lowering** — AST → MIR (simplified, SSA-like)
7. **Optimization** — Dead code elimination, inlining, constant folding
8. **Code Generation** — LLVM backend (initial), custom backend (future)

### 11.3 Error Architecture

Every compiler phase produces `Lesion` objects:

```necrosis
tissue Lesion {
    severity: Severity,      // Error | Warning | Note
    code: str,               // e.g., "E0001"
    location: Span,          // File + line + column
    message: str,            // Human-readable
    cause: Option[str],      // Root cause explanation
    reckoning: Vec[Span],    // Stack of related locations
    prognosis: str,          // Suggested fix
}
```

---

## 12. Build Milestones

### Phase 0: Bootstrap (Week 1-2)
- [ ] Tokenizer for full syntax
- [ ] Recursive descent parser
- [ ] AST data structures
- [ ] Basic CLI scaffold (`necrosis new`, `necrosis build`, `necrosis run`)

### Phase 1: Core (Week 3-4)
- [ ] Name resolution
- [ ] Type inference engine
- [ ] Primitive operations (int, float, bool, str)
- [ ] Functions and modules
- [ ] Basic borrow checker (ownership + immutable borrows)

### Phase 2: Types (Week 5-6)
- [ ] Structs and enums
- [ ] Generics
- [ ] Grafts (trait system)
- [ ] Pattern matching
- [ ] Mutable borrows
- [ ] Lifetimes

### Phase 3: std (Week 7-8)
- [ ] Vec, Map, Set
- [ ] String operations
- [ ] File I/O
- [ ] Iterator framework
- [ ] Option and Result

### Phase 4: Polish (Week 9-10)
- [ ] Error messages in pathology format
- [ ] Linter (`necrosis autopsy`)
- [ ] Formatter (`necrosis necrotize`)
- [ ] Test runner (`necrosis culture`)
- [ ] Documentation generator (`necrosis pathology`)
- [ ] Package manager (`necrosis debride`)

### Phase 5: Optimization (Ongoing)
- [ ] MIR and optimization passes
- [ ] LLVM backend
- [ ] Cross-compilation
- [ ] WASM target

---

## 13. Example Programs

### Hello World

```necrosis
// hello.nc

graft std::io;

rite main() -> void {
    io::println("Hello, necrosis");
}
```

### Fibonacci

```necrosis
rite fib(n: int) -> int {
    if n <= 1 { return n; }
    return fib(n - 1) + fib(n - 2);
}

rite main() -> void {
    for i in 0..10 {
        io::println(fib(i));
    }
}
```

### Generic Vec with Filter

```necrosis
graft std::collections::Vec;
graft std::io;

rite filter[T](items: &[T], predicate: fn(&T) -> bool) -> Vec[T] {
    vessel result: Vec[T] = Vec::new();
    for item in items {
        if predicate(item) {
            result.push(*item);
        }
    }
    return result;
}

rite is_even(n: &int) -> bool {
    return *n % 2 == 0;
}

rite main() -> void {
    vessel nums = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
    vessel evens = filter(&nums, is_even);
    for n in &evens {
        io::println(n);
    }
}
```

### Result and Error Propagation

```necrosis
rite read_file(path: str) -> Result {
    match std::io::read_to_string(path) {
        Ok(content) => return Ok(content),
        Err(e) => return Err("failed to read: " ++ e),
    }
}

rite process() -> Result {
    vessel data = read_file("input.txt")?;
    vessel processed = data.uppercase();
    std::io::write("output.txt", processed)?;
    return Ok(());
}

rite main() -> void {
    match process() {
        Ok(_) => io::println("success"),
        Err(e) => io::eprintln("lesion: " ++ e),
    }
}
```

---

## 14. Grammar (EBNF)

```ebnf
program         = { tome_item };

tome_item       = rite_decl
                | tissue_decl
                | graft_decl
                | impl_block
                | expose_stmt
                | graft_stmt
                | fossil_decl
                | vessel_decl
                ;

rite_decl       = "rite", ident, [generic_params], "(", [param_list], ")", ["->", tissue], block;

tissue_decl     = "tissue", ident, [generic_params], "{", { field_decl }, "}";

field_decl      = ident, ":", tissue, ",";

graft_decl      = "graft", ident, [generic_params], "{", { graft_item }, "}";

graft_item      = "rite", ident, "(", [param_list], ")", ["->", tissue], ";";

impl_block      = "impl", [generic_params], [tissue, "for"], tissue, "{", { rite_decl }, "}";

expose_stmt     = "expose", tome_item;

graft_stmt      = "graft", path, ["as", ident];

fossil_decl     = "fossil", ident, ":", tissue, "=", expr, ";";

vessel_decl     = "vessel", ["mut"], ident, [":", tissue], ["=", expr], ";";

param_list      = param, {",", param};
param           = ident, ":", tissue;

block           = "{", { stmt }, "}";

stmt            = expr_stmt
                | vessel_decl
                | fossil_decl
                | return_stmt
                | if_stmt
                | while_stmt
                | for_stmt
                | match_stmt
                | break_stmt
                | continue_stmt
                ;

expr_stmt       = expr, ";";
return_stmt     = "return", [expr], ";";
if_stmt         = "if", expr, block, ["else", block];
while_stmt      = "while", expr, block;
for_stmt        = "for", ident, "in", expr, block;
match_stmt      = "match", expr, "{", { arm }, "}";
arm             = pattern, "=>", (expr | block), ",";
break_stmt      = "break", [expr], ";";
continue_stmt   = "continue", ";";

expr            = assignment;
assignment      = logical_or, ["=", assignment];
logical_or      = logical_and, {"||", logical_and};
logical_and     = equality, {"&&", equality};
equality        = comparison, {("==" | "!="), comparison};
comparison      = term, {(">" | "<" | ">=" | "<="), term};
term            = factor, {("+" | "-" | "++"), factor};
factor          = unary, {("*" | "/" | "%"), unary};
unary           = ("!" | "-" | "&" | "&mut" | "~"), unary | postfix;
postfix         = primary, {call | index | field | method};
call            = "(", [arg_list], ")";
index           = "[", expr, "]";
field           = ".", ident;
method          = ".", ident, "(", [arg_list], ")";

primary         = literal
                | ident
                | path
                | "(", expr, ")"
                | block
                | array_literal
                | struct_literal
                | match_expr
                | if_expr
                ;

literal         = int_lit | float_lit | str_lit | char_lit | bool_lit;
int_lit         = digit, {digit};
float_lit       = digit, {digit}, ".", digit, {digit};
str_lit         = '"', {char}, '"';
char_lit        = "'", char, "'";
bool_lit        = "true" | "false";

array_literal   = "[", [expr, {",", expr}], "]";
struct_literal  = ident, "{", [field_init, {",", field_init}], "}";
field_init      = ident, ":", expr;

pattern         = ident
                | "_"
                | literal
                | ident, "(", [pattern, {",", pattern}], ")"
                | "(", pattern, ")"
                ;

generic_params  = "[", ident, {",", ident}, "]";
path            = ident, {"::", ident};
ident           = letter, {letter | digit | "_"};
```

---

## 15. Open Questions for Implementation

1. **Backend:** LLVM (faster to bootstrap) or custom codegen (more control)?
2. **Self-hosting:** Target is eventual self-hosting. What is the bootstrap language? Rust? OCaml?
3. **Package registry:** Self-hosted or Git-based like Go?
4. **Async:** Include `async`/`await` in v0.1 or defer?
5. **FFI:** C ABI compatibility from day one?
6. **Macros:** Hygienic macro system or defer?
7. **Cross-compile:** Initial targets: Linux x64, macOS ARM64, Windows x64?

---

*Document version: 0.1.0-alpha*  
*Generated for necrosis-lang.org*  
*Grid Rot mark finalized. Palette locked. Tissue system ready for implementation.*

# Necrosis Programming Language
## Complete Specification & Build Plan
### Version 0.3.0-alpha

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

The Grid Rot palette ships as the default token set of `std::ui`. Every Necrosis program starts life on brand.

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
| UI component / view | surface |
| reactive state | pulse |
| computed value | derived |
| scoped context | ambient |
| design constant | token |
| layout engine | skeleton |
| hot reload | transfusion |

---

## 2. Language Design Goals

Necrosis is a programming language for native desktop applications and websites. Functions, types, and modules define application logic. Declarative surfaces, reactive state, and design tokens describe the interface in the same language. The compilation targets include native desktop binaries and websites built with HTML, CSS, and WebAssembly.

1. **Minimal surface area.** Small syntax. No hidden complexity.
2. **Explicit decay.** All resources have a visible lifecycle. Memory, handles, references — nothing is implicit.
3. **Static by default.** Compile-time safety over runtime flexibility.
4. **Fearless necrosis.** Dead code is aggressively removed. Unused variables are compile-time errors.
5. **Clinical error messages.** Every error reads like a pathology report.
6. **First-class surfaces.** UI is a language construct: parsed, typed, and optimized by the compiler — never bolted on with macros.
7. **Enforced design.** Tokens, contrast, and accessibility are compile-time guarantees, not style guides.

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
| `void` | Absence of value | `()` |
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

// Pulse — reactive cell; reads inside surfaces are tracked
vessel count: pulse[int] = pulse(0);
```

### 3.3 Reference Tissues

```necrosis
vessel mut owned: ~str = ~"hello";     // owned (heap)
vessel borrowed: &str = &owned;        // immutable borrow
io::println(*borrowed);                // last use of the immutable borrow
vessel mutable: &mut str = &mut owned; // mutable borrow
*mutable = "updated";
```

The result of a call or an operator can be borrowed in place, as in
`total(&numbers(4))`. The value lives until the end of the enclosing block, so
returning a borrow of it is an error. `&mut` still needs a named `vessel`.

A rite can take `&mut Vec[T]`, `&mut Map[K, V]`, `&mut Set[T]`, or
`&mut Queue[T]` to change the caller's collection. The borrow ends when
the call returns.

```necrosis
graft std::collections::Vec;

rite record(cells: &mut Vec[str], name: str) {
    cells.push(name);
    cells[0] = "first";
}

rite main() {
    vessel mut cells: Vec[str] = Vec::new();
    record(&mut cells, "spore");
    io::println(cells[0]);
}
```

Inside the rite, `*cells = other;` replaces the whole collection. Write
`&mut *cells` to lend it to another rite and keep using it afterwards.
Passing `cells` itself hands the reference over. An owned collection is
passed as `&mut ~Vec[T]`.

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
vessel mut count: int = 0;
count = 5; // OK

// Immutable vessel (default)
vessel name: str = "necrosis";
// name = "other"; // ERROR: cannot mutate immutable vessel

// Type inference
vessel inferred = 42; // int, inferred

// Pattern destructuring
vessel (x, y) = point;
vessel (name, (_, size)) = entry;   // tuples nest, `_` skips a part
vessel mut (low, high) = (0, 10);   // `mut` applies to every name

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
vessel mut i: int = 0;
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
/// vessel result = factorial(5);
/// assert_eq(result, 120);
/// ```
rite factorial(n: int) -> int { }
```

Surface, token, pulse, derived, and ambient syntax are specified in Section 9 (Front-End Layer); their grammar productions are in Section 15.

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
- Records and enums can derive `Copy` if all fields and variant payloads implement `Copy`. A generic tissue derives it conditionally for the arguments that contribute to those fields and payloads.
- A generic rite can require `T: Copy` to reuse values of `T` or copy them through a shared reference. Callers must supply a tissue that implements `Copy`.

```necrosis
tissue Point {
    x: float,
    y: float,
}

derive Copy for Point;

rite main() -> void {
    vessel p1 = Point { x: 2.0, y: 3.0 };
    vessel p2 = p1; // Copy, not move
    io::println(p1.x);
    io::println(p2.y);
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
graft std::io;

tissue Point { x: float, y: float, }
tissue Rect { x: float, y: float, w: float, h: float, }

// Define a graft
graft Drawable {
    rite draw(&self) -> void;
    rite bounds(&self) -> Rect;
}

// Implement a graft
impl Drawable for Point {
    rite draw(&self) -> void {
        io::println("Point at ({self.x}, {self.y})");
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

tissue Single { value: Option[int], }

impl Iterator for Single {
    tissue Item = int;

    rite next(&mut self) -> Option[Item] {
        vessel value = self.value;
        self.value = None;
        return value;
    }
}
```

An implementation defines each associated tissue declared by the graft. In
an iterator graft with a single associated tissue named `Item`, a bare
`Option` return means `Option[Item]`.

A blanket implementation such as `impl[T: Ord] Ordered for T` applies to
every tissue satisfying its bound. Review its scope before adding another
implementation that could also provide the same method.

---

## 7. Error Handling

### 7.1 Result Tissue

```necrosis
rite divide(a: float, b: float) -> Result[float, str] {
    if b == 0.0 {
        return Err("division by zero");
    }
    return Ok(a / b);
}

rite compute() -> Result[float, str] {
    vessel a = divide(12.0, 2.0)?;
    vessel b = divide(a, 3.0)?;
    return Ok(b);
}

rite main() {
    match compute() {
        Ok(value) => io::println(value),
        Err(error) => io::println(error),
    }
    vessel fallback = match divide(12.0, 0.0) {
        Ok(value) => value,
        Err(_) => 0.0,
    };
    io::println(fallback);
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
| `std::env` | Command-line arguments |
| `std::fmt` | Formatting, display |
| `std::collections` | Vec, Map, Set, Queue |
| `std::str` | String operations |
| `std::mem` | Memory management |
| `std::ops` | Operator overloading |
| `std::cmp` | Comparison, ordering |
| `std::option` | Option type |
| `std::result` | Result type |
| `std::iter` | Iterator grafts |
| `std::ui` | Surfaces, widgets, tokens, backends (Section 9) |
| `std::text` | Fonts, shaping, text input |

### 8.2 Vec (Dynamic Array)

```necrosis
graft std::collections::Vec;

vessel mut nums: Vec[int] = Vec::new();
nums.push(1);
nums.push(2);
nums.push(3);

for n in &nums {
    io::println(n);
}

vessel first: Option[&int] = nums.get(0); // Borrows the element.
vessel last: Option[int] = nums.pop();   // Removes an owned element.
```

Native vectors support `int`, `bool`, `str`, records, tuples, enums,
`Option`, and `Result` with supported payloads. Indexing and iteration
use the vector's element tissue. `get` returns a borrowed element,
and `pop` returns an owned element.

`nums[i] = value` replaces an element of a mutable vector. An index outside
the vector ends the program with `lesion: index out of bounds`, for both reads
and writes. Fixed-size arrays and slices do not support index assignment yet.

### 8.3 Map (Hash Map)

```necrosis
graft std::collections::Map;

vessel mut scores: Map[str, int] = Map::new();
scores.insert("alice", 100);
scores.insert("bob", 85);

match scores.get("alice") {
    Some(score) => io::println(score),
    None => io::println("not found"),
}
```

Native maps and sets accept `int`, `bool`, and `str` as keys or set
elements. String keys compare their complete UTF-8 byte sequences.
Map values support `int`, `bool`, `str`, records, tuples, enums,
`Option`, and `Result` with supported payloads. Inserting an existing
map key replaces its value without changing the map's length.

`Set.insert` returns `true` when it adds a new element. Use
`Set.contains` to test membership.

`Queue[T]` removes elements in insertion order. `push` adds an element,
`peek` returns `Option[&T]` for the front element, and `pop` removes and
returns it as `Option[T]`. Queues support the same element tissues as vectors.

A collection can be a record field, an element of a `Vec` or a `Queue`, and a
value of a `Map`. A change goes to the collection in its place:

```necrosis
tissue Page {
    title: str,
    lines: Vec[str],
    parts: Vec[Page],
}

page.lines.push("one");
page.parts[0].lines[1] = "two";
```

A record can contain itself through a collection, as `parts` does. Map keys and
set elements cannot be collections. A collection cannot move out of an element,
or out of a record behind a reference. Only the backend `own` builds
collections inside other values. The others refuse a program that uses them.

### 8.4 Strings

| Method | Result |
|--------|--------|
| `text.len()` | Number of UTF-8 bytes |
| `text.is_empty()` | Whether the string has zero bytes |
| `text.trim()` | String without leading or trailing Unicode whitespace |
| `text.uppercase()` | Locale-independent Unicode uppercase, including mappings that expand |
| `text.slice(start, end)` | `Some(str)` for the half-open byte range, or `None` if the range is reversed, out of bounds, or splits a UTF-8 code point |
| `text.byte_at(index)` | `Some(int)` from 0 to 255 for the byte at `index`, or `None` outside the string |
| `text.parse()` | `Some(int)` for a signed decimal integer in range, or `None` for an invalid string |
| `text.split(separator)` | `Vec[str]` of pieces separated by exact matches to the separator |

`==`, `!=`, `<`, `<=`, `>`, and `>=` compare strings by their UTF-8 bytes. A
string sorts after any shorter string that it starts with. The order is the
same as Unicode code point order and does not depend on locale.

`parse` accepts ASCII digits with an optional leading `+` or `-`.
Use `trim` first if the input may contain surrounding whitespace.

`split` preserves empty pieces, including those before a leading separator
or after a trailing one. An empty separator produces one piece per Unicode
scalar value, with an empty piece at each end.

```necrosis
rite main() {
    match " 42 ".trim().parse() {
        Some(value) => io::println(value),
        None => io::println("invalid integer"),
    }
}
```

`std::str::from_bytes(&bytes)` makes a text from a `Vec[int]` with one byte in
each number. It returns `Result[str, str]` and leaves the vector as it is. A
zero byte is allowed. There are two errors, and both count the places from 0:

- `byte 3 is not between 0 and 255`: the first number that is no byte. All
  numbers are checked for this before the text is checked.
- `byte 3 is not UTF-8`: the place where the first broken character starts.

Only the backend `own` builds this rite. The others refuse a program that uses it.

### 8.5 Numbers

| Method | Result |
|--------|--------|
| `number.to_float()` | The `float` nearest to an `int`. Of two that are equally near, the one with an even last bit |
| `number.to_int()` | The `int` that is left when the fraction of a `float` is cut off |

`to_int` cuts towards zero, so `(-2.9).to_int()` is `-2`. It never ends the
program: a number that is too large gives the largest `int`, one that is too
small the smallest `int`, and NaN gives `0`. Only the backend `own` builds
these two methods. The others refuse a program that uses them.

When an `impl` of the program gives a number a method of the same name, that
method is called instead, and it works on every backend.

### 8.6 Formatting

`fmt::format` returns a `str`. Its first argument is a string literal.
Each `{}` inserts the next argument, which can be an `int`, `bool`, or `str`.
Write `{{` or `}}` for a literal brace. The checker requires one argument
per placeholder.

```necrosis
graft std::fmt;

rite main() {
    vessel count = 42;
    io::println(fmt::format("{{count: {}}}", count));
}
```

`panic` accepts the same template syntax when called with formatting
arguments. With a single argument, it prints the message as supplied.

### 8.7 Input, Output, and Arguments

| Rite | Result |
|------|--------|
| `std::env::args()` | `Vec[str]` of the program's arguments, without its own name |
| `std::io::read_line()` | `Ok(str)` with the next line of standard input |
| `std::io::read_all()` | `Ok(str)` with the rest of standard input, or `Err(str)` if it cannot be read or is not valid UTF-8 |
| `std::io::write_bytes(path, &bytes)` | `Ok(())` after writing one byte for each integer of a `Vec[int]`, or `Err(str)` if the file cannot be written or an integer is not from 0 to 255 |
| `std::io::read_bytes(path, &mut bytes)` | `Ok(())` after appending one integer from 0 to 255 to a `Vec[int]` for each byte of the file, or `Err(str)` if the file cannot be read, and then the vector is as it was |

A program whose arguments are not valid UTF-8 stops when it calls `args`.

```necrosis
graft std::env;

rite main() {
    for path in env::args() {
        io::println(path);
    }
}
```

### 8.8 Iterators

Import `std::iter::Iterator` to implement the graft on your own tissue.
Define its associated `Item` tissue and implement `next(&mut self)`.
A `for` loop calls `next` until it returns `None`.

`std::iter::map(source, transform)` consumes an iterator and returns a
`Vec` of transformed items. `std::iter::filter(source, keep)` returns a
`Vec` of the items for which `keep(&item)` returns `true`. Both rites
collect items in iteration order.

---

## 9. Front-End Layer (Surface Model)

Necrosis has a first-class UI language layer and a bundled component library, `std::ui`. The compiler checks and lowers surfaces. The library supplies the components and motion primitives used to build them. Three commitments define the compiler layer:

1. **The compiler owns the view tree.** Surfaces are parsed into a typed tree, checked against token and property tables, and optimized from full knowledge of their structure. No macros, no runtime reflection.
2. **Reactivity is static.** Dependencies between state and view are computed at compile time. No virtual DOM, no diffing, no manual memoization.
3. **The tree is backend-agnostic.** The same surface code lowers to a native GPU renderer or to real HTML + CSS on the web. The authoring model never knows which one is running.

### 9.1 Surfaces

A `surface` is a named UI component with typed props, local state, computed values, styling properties, and children.

```necrosis
// counter.nc — a complete reactive app

graft std::ui;

tissue Counter {
    count: pulse[int],
}

surface CounterView(model: Counter) {
    Column(spacing: token.space.md) {
        Text("Count: {model.count}") style type.body
        Button("Increment", on_press: rite() { model.count = model.count + 1 })
    }
}

rite main() -> void {
    ui::show(CounterView(Counter { count: pulse(0) }));
}
```

Typing rules (all enforced at compile time):

- Bare `name: value;` statements inside a surface body are **style properties**; they resolve against the property table of the enclosing element. Unknown property → lesion.
- Element constructors (`Column(...)`, `Text(...)`, custom surfaces) are **children**. A child whose tissue is not a valid child of its parent → lesion.
- Props are ordinary typed parameters. Missing or mistyped props → lesion.
- A surface name used as a value is its constructor: `ui::show(Greet)`.

```necrosis
// hello.nc — a window is just a surface
graft std::ui;

surface Greet {
    Text("Hello, necrosis") style type.display
}

rite main() -> void {
    ui::show(Greet);
}
```

### 9.2 Reactivity — pulse & derived

`pulse[T]` is a reactive cell. Any surface region that reads a pulse is statically recorded as a dependent of that pulse; when the pulse is written, exactly those regions re-render. There is no virtual DOM and no diffing — the compiler emits the invalidation plan at build time.

```necrosis
surface Stats(model: Counter) {
    derived doubled: int = model.count * 2;
    derived parity: str = if model.count % 2 == 0 { "even" } else { "odd" };

    Text("{model.count} → {doubled} ({parity})") style type.body
}
```

- `derived` values re-evaluate only when a pulse they read changes. Their dependencies are computed by the compiler, not declared by hand.
- A `derived` initializer may read pulses and immutable values. Writes, exclusive borrows, and calls without verified read-only effects are rejected.
- A string literal passed as the text argument to `Text` can interpolate a binding or dotted field path, such as `{doubled}` or `{model.count}`. Use `{{` and `}}` for literal braces. Pulse reads inside these placeholders are tracked.
- Pulse writes invalidate dependents immediately; within a frame, writes are coalesced (one layout, one paint).
- `pulse` is the one interior-mutable tissue. It is UI-affinity: pulses may only be written from the UI thread (or from work explicitly spawned onto it). This keeps the borrow checker unchanged.

Use `ui::spawn(rite() { model.count = model.count + 1; });` to explicitly
schedule a pulse write on the UI thread. The type checker accepts writes
inside a surface's event handler or an inline callback passed to
`std::ui::spawn`. The runtime's event signatures and thread-affinity
analysis belong to the surface backend.

### 9.3 Ambient (Scoped Context)

`ambient` is a typed, scoped environment — the mechanism for themes, locales, and injected services. Provide it on a region; read it anywhere below.

A child surface inherits the providers in scope at its use site. A closer provider with the same name shadows the inherited one. Each ambient read must have a provider of the same type on every construction path. A surface constructed independently, such as by `ui::show(Label)`, starts with an empty ambient scope.

```necrosis
// Providing — every nested surface can read it
ambient scheme: Scheme = Scheme::dark {
    Sidebar()
    Content()
}

// Reading
surface ThemedLabel(text: str) {
    Text(text) { color: ambient(scheme).foreground }
}
```

### 9.4 Tokens (Design Constants)

A `token` is a named design decision: color, spacing, type style, radius, duration. Tokens are compile-time constants with named appearance variants. `std::ui` ships a default token set — the Grid Rot palette plus a base type scale — so a hello-world surface compiles with zero configuration.

```necrosis
// theme.nc

token ink: color = #14120F {
    dark = #F4F1EA;      // dark-appearance variant
}
token paper: color = #F4F1EA {
    dark = #14120F;
}
token accent: color = #C1121F;
token space.md: length = 16px;
token radius.card: length = 12px;
token type.body: text_style = { size: 16px, weight: 400, leading: 1.5 };
token type.heading: text_style = { size: 28px, weight: 600, leading: 1.2 };
```

Rules:

- Style properties and element arguments may reference any in-scope token via `token.path`. Unresolved token → lesion.
- Hard-coded raw values where a token exists are autopsy warnings (Section 9.7).
- Tokens form the design system of a project; `expose token` publishes a reusable theme tome.
- Import a theme tome with `graft theme;` to make its exported tokens available. A token declared in the current tome takes precedence. If two imported theme tomes expose the same path, the compiler reports both declarations. The bundled `std::theme` supplies defaults for paths with no project declaration.

### 9.5 Styling

Style properties are typed (`color`, `length`, `text_style`, `duration`, …) and checked at compile time. A `style` attribute applies a token in one step (`style type.body` is sugar for the font/size/leading properties of that token).

```necrosis
surface Card(title: str, body_text: str) {
    padding: token.space.lg;
    background: token.paper;
    radius: token.radius.card;

    Column(spacing: token.space.sm) {
        Text(title) style type.heading
        Text(body_text) {
            font: token.type.body,
            color: token.ink,
            opacity: 0.7,
        }
    }
}
```

### 9.6 Layout — skeleton

Layout is flexbox/grid semantics computed by `skeleton`, the Necrosis layout engine (Taffy-class). Container widgets: `Row`, `Column`, `Grid`, `Scroll`, `Overlay`, `Spacer`. Adaptive interfaces use conditional properties:

```necrosis
when width < 600px {
    padding: token.space.sm;
}
```

`when` conditions are re-evaluated by skeleton on viewport/parent-size change — no JavaScript-style media query layer, no re-render of untouched regions.

### 9.7 Accessibility & Design Enforcement

Autopsy (the linter) carries design rules as first-class checks:

- **Contrast.** Token pairs used together as foreground/background are checked at token definition; below WCAG AA (4.5:1 body, 3:1 large) is a compile-time warning naming the pair and both ratios.
- **Labels.** Interactive elements require a visible label or an explicit `label:` property. Missing → warning (error under `autopsy --strict`).
- **Token discipline.** Raw values where a token exists → warning with the token suggestion.
- **Hit targets.** Interactive elements below minimum touch size → warning.

Accessibility roles are intrinsic to the tree: widgets carry semantic roles, which the web backend emits as ARIA attributes and the native backend exposes through platform accessibility APIs.

### 9.8 Rendering Backends

| Backend | Target | Output |
|---------|--------|--------|
| native | desktop apps | GPU-composited retained renderer (wgpu-class): tiled draw lists, glyph-atlas text, damage tracking |
| web | websites, web apps | Real HTML + CSS, server/static rendered; interactive regions compile to minimal WASM islands |
| webgpu (future) | app-like products on web | Pixel-identical canvas rendering over WebGPU |

Web strategy: content sites must remain indexable, accessible, and fast on low-end devices, so DOM + CSS is the v1 web backend — sites ship HTML and CSS by default, and WASM only for regions that read pulses. The WebGPU canvas backend is reserved for future app-like targets; because the UI model is backend-agnostic, it arrives without changing application code.

### 9.9 Performance Targets

| Metric | Target |
|--------|--------|
| Sustained animation on integrated GPUs | 120 fps |
| Input → pixels, p95 | < 8 ms |
| Cold start, hello window | < 16 ms |
| Web island payload (gzipped) | < 50 KB |

The first three metrics gate the Phase 5 native UI release. GPUI-class native rendering and Makepad-class iGPU behavior are the reference points. The island payload budget gates the Phase 4 web release. Browser presentation and latency measurements establish a baseline for the native showcase.

### 9.10 Transfusion (Hot Reload)

`necrosis watch` keeps a live process and patches it incrementally:

- Surface/token/style edits rebuild only affected surfaces; the view tree is rebuilt in place.
- Pulse values survive reload, preserved by tissue and field name; mismatches are reported as lesions instead of crashing.
- Token- and style-only edits apply without recompiling logic; target refresh under 100 ms.

### 9.11 Preview

`necrosis preview` opens the running surface tree in a native window and, for the web backend, in a browser simultaneously. Both stay live under transfusion, so designers and developers see the same truth.


### 9.12 First-release UI library

Ship `std::ui` with the first app-ready web release. The first native desktop
release ships the same component and motion contract. The library ships with
the toolchain and uses ordinary surfaces, functions, and tokens so developers
can extend it in Necrosis. Compiler bootstrap releases can precede this gate.

The initial library includes layout, text, input, buttons, lists, dialogs,
overlays, and scroll containers. The same component contracts cover keyboard
and pointer input, focus, disabled states, and accessible names.

Use `List { ... }` for an unordered list or `List(ordered: true) { ... }`
for an ordered list. Each visible child becomes a list item and can contain a
surface or a layout. `Input(label: "Specimen name")` renders a named text
field, and `Button("Archive", disabled: true)` renders a disabled button.

```necrosis
Dialog("Specimen details", trigger: "View specimen", dismiss: "Done") {
    Input(label: "Inventory identifier")
}
```

On the web, `Dialog` renders a titled native modal with an opener and a
dismiss button. Opening moves focus inside and makes the rest of the page
inert. Escape or the dismiss button closes the dialog and returns focus to the
opener. The generated controls use HTML Invoker Commands, supported from
Chrome and Edge 135, Firefox 144, and Safari 26.2. Browser conformance sends
keyboard input through Chromium and inspects its accessibility tree for
list items, named controls, modal state, and the hidden background.

`std::ui::anatomy` bundles the official Grid Rot components, motion presets,
and examples for a mature audience. Give its public API a dark, graphic
medical vocabulary. Keep ordinary semantic roles and developer-provided
labels available to assistive technology. Effects, copy, and colors come
from replaceable tokens and presets so developers can set their app's
visual tone.

Provisional anatomy names for the first showcase:

| Name | Role |
| --- | --- |
| `Clamp` | Button with press, focus, and disabled states |
| `Cavity` | Layout container for nested surfaces |
| `Membrane` | Dismissible modal overlay that manages focus |
| `Suture` | Spring that follows a changing target |
| `Incision` | Clipped reveal between views |
| `Hemorrhage` | Masked spill effect for an accent or transition |
| `NecroticBloom` | Layered opacity and distortion effect for a reveal |

The bundled web tome includes `Cavity(title, body) { ... }` for themed
content and nested surfaces, `Field(label, placeholder)` for a themed text
field, `Clamp(label, disabled, action)` for a themed button with a
`fn() -> void` callback, and `Membrane(title, body, trigger, dismiss)` for a
themed text dialog. The `demo/phase4-anatomy.nc` example uses all four.

### 9.13 Motion

Launch motion is part of the library contract. Support state transitions,
keyframes, springs, parallel and sequential timelines, staggered children,
and layout transitions for items that enter, leave, or change position.
A transition can retarget mid-flight. It starts from the current rendered
value, and springs carry their current velocity into the new target.

Surfaces use typed values and motion tokens for durations, easing, and
springs. The compiler lowers animation intent into the shared surface plan.
Start with transform, opacity, color, and clipping. Effects that need
expensive painting must have a bounded implementation. Static web content
remains readable before any interactive region starts, and web motion uses
CSS where it can express the same behavior. Native motion uses the retained
renderer and stops scheduling frames once effects finish.

Keyboard focus, hit testing, and accessible labels remain functional while
components move. Reduced-motion mode replaces large movement and decorative
effects with brief fades or immediate state changes. State changes and
completion callbacks retain their meaning in both modes.

The launch showcase must exercise an interruptible spring, a staggered
keyframe sequence, and a layout transition. Verify normal and reduced
motion on web first and again on native. Measure the showcase against the
performance targets in §9.9.

---

## 10. Toolchain Commands

```bash
# Create new project
necrosis new myproject       # or: necrosis genesis myproject

# Build
cd myproject
necrosis build               # compiles to `target/debug/cyst`
necrosis build --release     # optimized build
necrosis build --web         # web backend: HTML + CSS + WASM islands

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
necrosis autopsy --strict    # design + a11y warnings become errors

# Hot reload + preview
necrosis watch               # transfusion: rebuild on change, keep pulse state
necrosis preview             # live native window + browser preview
necrosis preview --web       # browser only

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

## 11. Project Structure

```
myproject/
├── Necrosis.toml          # Project manifest
├── src/
│   ├── main.nc            # Entry point (binary)
│   ├── lib.nc             # Library root (optional)
│   ├── theme.nc           # Tokens (optional)
│   └── utils/
│       └── math.nc        # Sub-module
├── assets/                # Fonts, images (bundled by necrose)
├── tests/
│   └── integration.nc     # Integration cultures
├── examples/
│   └── demo.nc            # Usage examples
├── docs/
│   └── intro.md           # Custom pathology
└── target/
    ├── debug/
    │   └── cyst           # Build artifact
    └── web/               # Web backend output: HTML + CSS + WASM islands
```

### 11.1 Necrosis.toml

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

[web]
backend = "dom"            # "dom" (default) or "webgpu" (future)
```

### 11.2 C interoperation

Use `extern "C" rite` to share an integer function with C. End the
declaration with a semicolon to import a C symbol. Supply a body to export
the Necrosis rite under its declared name. On native targets, `int` uses
the C `int64_t` representation, and a rite may return `void`.

```necrosis
extern "C" rite adjust(value: int) -> int;
extern "C" rite double_value(value: int) -> int {
    return value * 2;
}

rite main() {
    io::println(adjust(20));
}
```

```c
#include <stdint.h>

extern int64_t double_value(int64_t);

int64_t adjust(int64_t value) {
    return double_value(value + 1);
}
```

Add the C source path relative to the project root in `Necrosis.toml`.

```toml
[native]
sources = ["bridge.c"]
```

---

## 12. Compiler Architecture

### 12.1 Pipeline

```
Source (.nc)
    ↓
Lexer → Tokens
    ↓
Parser → AST (surface tree included)
    ↓
Name Resolution → Annotated AST
    ↓
Type Checker → Typed AST (surfaces, properties, tokens verified)
    ↓
Borrow Checker → Verified AST
    ↓
Reactivity Lowering → Invalidation Plan (pulse dependency graph)
    ↓
MIR (Mid-level IR)
    ↓
Optimization Passes
    ↓
┌─ Native Backend → GPU draw data → binary (cyst)
└─ Web Backend   → HTML + CSS + WASM islands
```

### 12.2 Phases

1. **Lexical Analysis** — Tokenize `.nc` source
2. **Parsing** — Build AST using recursive descent; surfaces parse into a typed view tree
3. **Name Resolution** — Resolve imports, scopes, symbols, tokens
4. **Type Checking** — Hindley-Milner inference + graft bounds; surface property and child type checking
5. **Borrow Checking** — Ownership analysis, lifetime validation
6. **Reactivity Lowering** — Compute pulse dependency graph and per-region invalidation masks
7. **Lowering** — AST → MIR (simplified, SSA-like)
8. **Optimization** — Dead code elimination, inlining, constant folding
9. **Code Generation** — Native backend (Cranelift, initial; optional LLVM pass later) or web backend (HTML/CSS/WASM)

### 12.3 Error Architecture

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

## 13. Build Milestones

### Phase 0: Bootstrap (Week 1-2)
- [ ] Tokenizer for full syntax
- [ ] Recursive descent parser
- [ ] AST data structures (including surface declarations)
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

### Phase 4: Surface (Week 9-12)
- [ ] surface / token / pulse / derived / ambient parsing and AST
- [ ] Typed property checking and token resolution
- [ ] Reactivity lowering (static dependency graph)
- [ ] Web backend: HTML + CSS emission for static sites
- [ ] Transfusion v1 (hot reload for surfaces and tokens)

### Phase 5: std::ui (Week 13-16)
- [ ] Native GPU backend: window, swapchain, damage tracking
- [ ] Core widget set (Text, Button, Row, Column, Grid, Scroll, Input, Overlay)
- [ ] skeleton layout engine (flexbox + grid)
- [ ] WASM islands for interactive web regions
- [ ] autopsy design lints: contrast, labels, token discipline, hit targets

### Phase 6: Polish (Week 17-18)
- [ ] Error messages in pathology format
- [ ] Formatter (`necrosis necrotize`)
- [ ] Test runner (`necrosis culture`)
- [ ] Documentation generator (`necrosis pathology`)
- [ ] Package manager (`necrosis debride`)
- [ ] Performance targets validated as release gates (Section 9.9)

### Phase 7: Optimization (Ongoing)
- [ ] MIR and optimization passes
- [ ] LLVM backend
- [ ] Cross-compilation
- [ ] Core WASM target
- [ ] WebGPU canvas backend
- [ ] Mobile targets (iOS, Android)

---

## 14. Example Programs

### Hello World

```necrosis
// hello.nc

graft std::io;

rite main() -> void {
    io::println("Hello, necrosis");
}
```

### Hello Surface

```necrosis
// greet.nc — a native window with one line of UI
graft std::ui;

surface Greet {
    Text("Hello, necrosis") style type.display
}

rite main() -> void {
    ui::show(Greet);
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

### Counter (Reactive UI)

```necrosis
graft std::ui;

tissue Counter {
    count: pulse[int],
}

surface CounterView(model: Counter) {
    padding: token.space.lg;
    background: token.paper;

    Column(spacing: token.space.md) {
        Text("Count: {model.count}") style type.heading
        Button("Increment", on_press: rite() { model.count = model.count + 1 })
    }
}

rite main() -> void {
    ui::show(CounterView(Counter { count: pulse(0) }));
}
```

### Generic Vec with Filter

```necrosis
graft std::collections::Vec;
graft std::io;

rite filter[T: Copy](items: &[T], predicate: fn(&T) -> bool) -> Vec[T] {
    vessel mut result: Vec[T] = Vec::new();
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

## 15. Grammar (EBNF)

```ebnf
program         = { tome_item };

tome_item       = rite_decl
                | tissue_decl
                | enum_decl
                | derive_copy
                | type_alias
                | graft_decl
                | impl_block
                | expose_stmt
                | graft_stmt
                | fossil_decl
                | vessel_decl
                | token_decl
                | surface_decl
                ;

rite_decl       = "rite", ident, [generic_params], "(", [param_list], ")", ["->", tissue], block;

tissue_decl     = "tissue", ident, [generic_params], "{", { field_decl }, "}";
type_alias      = "tissue", ident, [generic_params], "=", tissue, ";";
enum_decl       = "tissue", ident, [generic_params], "{", variant_decl,
                  { ",", variant_decl }, [","], "}";
variant_decl    = ident, ["(", [tissue, {",", tissue}, [","]], ")"];
derive_copy     = "derive", "Copy", "for", path, ";";

field_decl      = ident, ":", tissue, ",";

graft_decl      = "graft", ident, [generic_params], "{", { graft_item }, "}";

graft_item      = "rite", ident, "(", [param_list], ")", ["->", tissue], ";"
                | "tissue", ident, ";";

impl_block      = "impl", [generic_params], [tissue, "for"], tissue,
                  "{", { rite_decl | associated_tissue }, "}";
associated_tissue = "tissue", ident, "=", tissue, ";";

expose_stmt     = "expose", tome_item;

graft_stmt      = "graft", path, ["as", ident];

fossil_decl     = "fossil", ident, ":", tissue, "=", expr, ";";

vessel_decl     = "vessel", ["mut"], ident, [":", tissue], ["=", expr], ";"
                | "vessel", ["mut"], vessel_tuple, [":", tissue], "=", expr, ";";
vessel_tuple    = "(", vessel_part, ",", vessel_part, {",", vessel_part}, [","], ")";
vessel_part     = ident | "_" | vessel_tuple;

token_decl      = "token", dotted_path, ":", tissue, "=", expr, [variants], ";";
variants        = "{", { ident, "=", expr, ";" }, "}";

surface_decl    = "surface", ident, ["(", [param_list], ")"], surface_body;
surface_body    = "{", { surface_item }, "}";
surface_item    = property
                | element
                | derived_decl
                | vessel_decl
                | ambient_stmt
                | when_block
                ;
when_block      = "when", expr, surface_body;
property        = ident, {".", ident}, ":", expr, ";";
element         = ident, ["(", [arg_list], ")"], [style_attr], ["{", { surface_item }, "}"];
style_attr      = "style", dotted_path;
dotted_path     = ident, {".", ident};
derived_decl    = "derived", ident, ":", tissue, "=", expr, ";";
ambient_stmt    = "ambient", ident, ":", tissue, "=", expr, surface_body;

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
                | "(" , expr, ")"
                | block
                | array_literal
                | struct_literal
                | match_expr
                | if_expr
                ;

literal         = int_lit | float_lit | str_lit | char_lit | bool_lit
                | length_lit | duration_lit | color_lit;
int_lit         = digit, {digit};
float_lit       = digit, {digit}, ".", digit, {digit};
str_lit         = '"', {char}, '"';
char_lit        = "'", char, "'";
bool_lit        = "true" | "false";
length_lit      = number, "px";
duration_lit    = number, "ms";
color_lit       = "#", hexbyte, [hexbyte, hexbyte];
hexbyte         = hex, hex;
hex             = digit | "a" | "b" | "c" | "d" | "e" | "f"
                | "A" | "B" | "C" | "D" | "E" | "F";
number          = digit, {digit};

array_literal   = "[", [expr, {",", expr}], "]";
struct_literal  = ident, "{", [field_init, {",", field_init}], "}";
field_init      = ident, ":", expr;

pattern         = ident
                | "_"
                | literal
                | path, "(", [pattern, {",", pattern}], ")"
                | ident, "::", path
                | "(", [pattern, {",", pattern}, [","]], ")"
                | path, "{", [pattern_field, {",", pattern_field}, [","]], "}"
                ;
pattern_field   = ident, [":", pattern];

generic_params  = "[", ident, {",", ident}, "]";
path            = ident, {"::", ident};
ident           = letter, {letter | digit | "_"};
```

A record pattern can list fields in any order. An omitted field matches any
value. A field name by itself binds that field to a variable of the same name.
A single-element tuple pattern uses a trailing comma, as in `(value,)`.

Property names inside `surface_item` resolve against the property table of the enclosing element; unknown properties are static lesions, not runtime no-ops.

---

## 16. Open Questions for Implementation

1. **Backend:** LLVM (faster to bootstrap) or custom codegen (more control)? — **Resolved (0.3): see necrosis-plan-v0.1.md Resolution Log.**
2. **Self-hosting:** Target is eventual self-hosting. What is the bootstrap language? Rust? OCaml? — **Resolved (0.3): see necrosis-plan-v0.1.md Resolution Log.**
3. **Package registry:** Self-hosted or Git-based like Go? — **Resolved (0.3): see necrosis-plan-v0.1.md Resolution Log.**
4. **Async:** Include `async`/`await` in v0.1 or defer? — **Resolved (0.3): see necrosis-plan-v0.1.md Resolution Log.**
5. **FFI:** C ABI compatibility from day one? — **Resolved (0.3): see necrosis-plan-v0.1.md Resolution Log.**
6. **Macros:** Hygienic macro system or defer? — **Resolved (0.3): see necrosis-plan-v0.1.md Resolution Log.**
7. **Cross-compile:** macOS ARM64 and Linux x64 are the first native targets. WebAssembly follows for the web backend. Windows x64 support starts after the self-hosted Necrosis compiler passes the source bootstrap and Rust retirement gates. See the roadmap resolution log.
8. **Text input & IME:** Editing-grade text field with IME support on the native GPU backend — Phase 5 scope or deferred?
9. **Motion syntax:** The launch contract is defined in §9.13. The property and timeline syntax still needs design and prototype validation.
10. **WebGPU canvas backend:** Timeline for the pixel-identical web target alongside the DOM/CSS emitter?

---

*Document version: 0.3.0-alpha*  
*Generated for necrosis-lang.org*  
*Front-End Layer added: surfaces, pulse, tokens, dual backends. Grid Rot palette locked as default theme. Performance targets are release gates. Resolution Log applied from necrosis-plan-v0.1.md.*

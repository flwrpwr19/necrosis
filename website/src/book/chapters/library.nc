surface Chapter {
    Heading("Standard library", level: 1)
    Paragraph("All that comes with the compiler, with a line on each item. Import a tome with graft, or one name from it.")

    Paragraph("The generated reference has the exact signatures and the source comments. It leaves out the methods, such as `push`, and the widgets. You find those on this page only.")
    Link("Open the generated reference", href: "../../book/std/index.html")

    Heading("`std::io`")
    List {
        Text("`print(value)` writes a value to standard output.")
        Text("`println(value)` does the same and ends the line.")
        Text("`eprintln(value)` writes a line to standard error.")
        Text("`read_line()` returns the next line of standard input as `Result[str, str]`. It is empty at the end of the input.")
        Text("`read_all()` returns the rest of standard input as `Result[str, str]`.")
        Text("`read_to_string(path)` returns the text of a file as `Result[str, str]`.")
        Text("`write(path, content)` replaces a file with a text and returns `Result[void, str]`.")
        Text("`read_bytes(path, bytes)` adds the bytes of a file to a `&mut Vec[int]`, as numbers from 0 to 255.")
        Text("`write_bytes(path, bytes)` writes the numbers of a `&Vec[int]` as bytes. A number outside 0 to 255 is an error, and the file stays as it was.")
    }

    Heading("`std::env`")
    List {
        Text("`args()` returns the arguments of the program as `Vec[str]`, without its own name.")
    }

    Heading("`std::fmt`")
    List {
        Text("`format(template, values...)` returns the template with a value in the place of each `{{}}`.")
        Text("`display(value)` turns a number, a `bool`, a `char` or a text into a `str`.")
    }

    Heading("`std::str`")
    Paragraph("These are also methods of `str`: write `line.trim()`.")
    List {
        Text("`len(value)` counts the bytes.")
        Text("`trim(value)` removes white space at both ends.")
        Text("`uppercase(value)` returns the text in capitals.")
        Text("`split(value, separator)` returns the pieces as `Vec[str]`, with the empty ones.")
        Text("`slice(value, start, end)` returns the bytes from `start` up to `end` as `Option[str]`.")
        Text("`byte_at(value, index)` returns one byte as `Option[int]`.")
        Text("`from_bytes(bytes)` makes a text from a `&Vec[int]`, as `Result[str, str]`. It is not a method, and only `--backend own` builds it.")
        Text("`parse(value)` reads a decimal integer as `Option[int]`. Surrounding spaces give `None`, so trim first.")
    }

    Heading("`std::option`")
    List {
        Text("`Option[T]` is `Some(value)` or `None`. You can use it without an import.")
    }

    Heading("`std::result`")
    List {
        Text("`Result[T, E]` is `Ok(value)` or `Err(error)`. You can use it without an import, and `?` passes the error on.")
    }

    Heading("`std::collections`")
    Paragraph("Create each of them with `new()`. All have `len()` and `is_empty()`.")
    Heading("`Vec[T]`, a list", level: 3)
    List {
        Text("`push(value)` adds a value at the end.")
        Text("`pop()` removes the last value and returns it as `Option[T]`.")
        Text("`get(index)` borrows a value as an `Option`.")
        Text("`list[index]` reads or replaces a value. A wrong index stops the program.")
    }
    Heading("`Map[K, V]`, values by key", level: 3)
    List {
        Text("`insert(key, value)` stores a value and replaces the one before.")
        Text("`get(key)` borrows the value as an `Option`.")
    }
    Heading("`Set[T]`, distinct values", level: 3)
    List {
        Text("`insert(value)` stores a value and returns `true` if it was new.")
        Text("`contains(value)` tells you whether the value is there.")
    }
    Heading("`Queue[T]`, first in, first out", level: 3)
    List {
        Text("`push(value)` adds a value at the back.")
        Text("`pop()` removes the front value and returns it as `Option[T]`.")
        Text("`peek()` borrows the front value as an `Option`.")
    }

    Heading("`std::iter`")
    List {
        Text("`Iterator` is the graft for types that a `for` loop can walk over. It has a tissue `Item` and the method `next`.")
        Text("`map(source, transform)` calls a rite on each item of an iterator and returns the results as a `Vec`.")
        Text("`filter(source, keep)` returns a `Vec` with the items for which the rite returns `true`.")
    }
    Paragraph("Both take an iterator, not a `Vec`.")

    Heading("`std::ui`")
    Paragraph("`ui::show(Surface)` in `main` picks the surface to open. You can use the widgets without an import.")
    List {
        Text("`Text(text)` is a piece of text.")
        Text("`Heading(text, level: 2)` is a heading of level 1 to 6.")
        Text("`Paragraph(text)` is a paragraph.")
        Text("`Link(text, href: address)` links to a path, a `#name` on the page, or an HTTP address.")
        Text("`Button(label, on_press: rite, disabled: false)` runs a rite.")
        Text("`Input(label: text, value: text, placeholder: text, disabled: false)` is a line to type in. The native preview also knows `on_change`.")
        Text("`List(ordered: false)` puts each child in a list item.")
        Text("`Dialog(label, trigger: text, dismiss: text)` opens over the page. The two texts are its buttons.")
        Text("`Row(spacing: length)` and `Column(spacing: length)` arrange their children in a line. Both take `align`.")
        Text("`Grid(columns: 3, spacing: length)` arranges its children in a grid. It also takes `rows`.")
        Text("`Scroll` scrolls its contents.")
        Text("`Overlay` stacks its children.")
        Text("`Spacer()` takes the free space.")
    }
    Paragraph("All of them take the properties from the chapters on tokens and motion.")
    Link("Style one widget", href: "tokens.html#style-one-widget")

    Heading("`std::ui::anatomy`")
    List {
        Text("`Cavity(title, body)` is a panel. Put more widgets in its block.")
        Text("`Clamp(label, disabled, action)` is a button.")
        Text("`Membrane(title, body, trigger, dismiss)` is a dialog with a text.")
        Text("`Field(label, placeholder)` is an input with a visible label.")
    }

    Heading("`std::theme`")
    Paragraph("Surfaces see these tokens without an import. Write `token.` before the name.")
    List {
        Text("`ink` is the color of text, light in dark mode.")
        Text("`paper` is the color of backgrounds, dark in dark mode.")
        Text("`accent` is a red.")
        Text("`space.sm`, 8 pixels")
        Text("`space.md`, 16 pixels")
        Text("`space.lg`, 24 pixels")
        Text("`radius.card`, 12 pixels, rounds corners.")
        Text("`type.body`, 16 pixels, weight 400, is for running text.")
        Text("`type.heading`, 28 pixels, weight 600, is for headings.")
        Text("`type.display`, 40 pixels, weight 600, is for large titles.")
    }

    Heading("Without an import")
    List {
        Text("`panic(template, values...)` stops the program with a message.")
        Text("`assert_eq(left, right)` stops the program or culture if the values differ.")
        Text("`pulse(value)` creates a pulse for a surface.")
    }
}

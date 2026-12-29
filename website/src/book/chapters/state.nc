surface Chapter {
    Heading("State and events", level: 1)
    Paragraph("Keep changing values in pulses. The surface updates the parts that read them.")

    Heading("Pulses")
    Paragraph("A `pulse[int]` holds a number that a surface watches. Read and write it like a field. Here the button writes and the text follows.")
    Link("book-counter.nc", href: "#web-book-counter")
    Paragraph("The compiler knows which texts read which pulse. A press on the button changes that text and leaves the rest of the page alone.")

    Heading("Derived values")
    Paragraph("A `derived` value comes from pulses, and you never set it yourself. `full` turns the button off and `remaining` counts down.")
    Link("book-capacity.nc", href: "#web-book-capacity")

    Heading("Show and hide")
    Paragraph("`when` shows its contents as long as the condition holds. A derived text can choose between sentences. Refuse three specimens to see both change.")
    Link("intake.nc", href: "#web-intake")

    Heading("Event handlers")
    Paragraph("`on_press` takes a rite without a name. On the web, a handler may use local vessels, `if` and loops, and it may write `int` pulses. Pulses of other types and typing in an `Input` do not reach the web backend yet.")
    Paragraph("To put a derived text on a web page, write it with braces: `Text(\"{{mood}}\")`. `Text(mood)` does not compile there.")
}

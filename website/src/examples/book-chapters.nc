surface Borrow {
    Heading("Language and UI tour", level: 1)
    Heading("Borrow a value")
    Paragraph("A tissue groups fields into a type. Batch owns one integer. Passing &batch lets the rite read its fields and leaves the caller free to use the batch again.")
    Paragraph("Save this example and run its culture. Change the expected count from six to five to see a failed assertion.")
}

surface Counter {
    Heading("Update a surface")
    Paragraph("Press the button to record a sample. The count lives in a pulse. The button writes to it and the text reads it. The web backend tracks the read and updates the count in place.")
    Paragraph("Use preview while editing the example. The build command saves a standalone page in target/web/index.html.")
}

surface Capacity {
    Heading("Derive a value from a pulse")
    Paragraph("The tray holds three samples. The derived value remaining counts the open slots. The derived value full disables Add sample and shows a message when the tray is full.")
    Paragraph("Fill the tray, then empty it. Empty tray writes zero to the pulse and updates all three readers.")
}

surface Reference {
    Heading("Explore the standard library")
    Paragraph("Use graft to import a tome or one of its exposed symbols. The reference includes the declarations bundled with the compiler. You can also generate a local copy.")
    Link("Open the standard library reference", href: "../book/std/index.html")
}

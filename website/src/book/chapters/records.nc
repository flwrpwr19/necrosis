surface Chapter {
    Heading("Records and variants", level: 1)
    Paragraph("Describe your data with tissues: a record has fields, and a variant type is one of several shapes.")

    Heading("Records")
    Paragraph("A `tissue` with `name: type` fields is a record. Rites in an `impl` block become its methods. `&self` reads the record and `&mut self` changes it.")
    Link("records.nc", href: "#run-records")
    Paragraph("Write a trailing comma after the last field. The formatter does it for you.")

    Heading("Variants")
    Paragraph("A `tissue` can list variants instead. Each variant has a name and may carry values. A value of the type is one of them.")
    Link("variants.nc", href: "#run-variants")
    Paragraph("`match` looks at the variant and gives you the values inside. The next chapter covers it.")
}

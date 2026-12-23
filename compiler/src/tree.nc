// The syntax tree: a header, then nodes, in one flat vector of integers.
//
// A node is five integers and its children: kind, first token, last token,
// detail, child count, child, child... A child is the index of another node, or
// NONE where an optional part or a whole list is absent. The detail is the token
// that holds the name, value or operator. A path runs from its first name for as
// long as separators follow, so its first token is enough.
//
// Tokens are rows of three integers: kind, start, end.

graft std::collections::Vec;

// The header. The parser's cursor lives here so that one vector is passed around.
expose fossil POSITION: int = 0;
expose fossil DEPTH: int = 1;
expose fossil FIRST_FAULT: int = 2;
expose fossil LAST_FAULT: int = 3;
expose fossil ROOT: int = 4;
expose fossil HEADER: int = 5;

// Offsets inside a node.
expose fossil FIRST: int = 1;
expose fossil LAST: int = 2;
expose fossil DETAIL: int = 3;
expose fossil COUNT: int = 4;
expose fossil CHILDREN: int = 5;

expose fossil NONE: int = 0;

// Nodes with a span.
expose fossil DERIVE_COPY: int = 1;
expose fossil EXPOSE: int = 2;
expose fossil IMPL: int = 3;
expose fossil SURFACE_BODY: int = 4;
expose fossil WHEN: int = 5;
expose fossil BLOCK: int = 6;
expose fossil TAIL: int = 7;
expose fossil UNPACK: int = 8;
expose fossil MUT_UNPACK: int = 9;
expose fossil RETURN: int = 10;
expose fossil BREAK: int = 11;
expose fossil CONTINUE: int = 12;
expose fossil WHILE: int = 13;
expose fossil CONTROL: int = 14;
expose fossil EXPRESSION: int = 15;
expose fossil ARM: int = 16;

// A span and a name.
expose fossil RITE: int = 17;
expose fossil EXTERN_C: int = 18;
expose fossil CULTURE: int = 19;
expose fossil TISSUE: int = 20;
expose fossil FIELD: int = 21;
expose fossil ENUM: int = 22;
expose fossil VARIANT: int = 23;
expose fossil TYPE_ALIAS: int = 24;
expose fossil GRAFT: int = 25;
expose fossil GRAFT_RITE: int = 26;
expose fossil FOSSIL: int = 27;
expose fossil VESSEL: int = 28;
expose fossil MUT_VESSEL: int = 29;
expose fossil TOKEN_VARIANT: int = 30;
expose fossil SURFACE: int = 31;
expose fossil ELEMENT: int = 32;
expose fossil DERIVED: int = 33;
expose fossil AMBIENT: int = 34;
expose fossil PARAM: int = 35;
expose fossil FOR: int = 36;

// A span and a path.
expose fossil IMPORT: int = 37;
expose fossil TOKEN: int = 38;
expose fossil PROPERTY: int = 39;

// A path. From here on, the dump leaves the span out.
expose fossil STYLE: int = 40;
expose fossil VARIANT_PATTERN: int = 41;
expose fossil STRUCT_PATTERN: int = 42;
expose fossil PATH: int = 43;
expose fossil NAMED: int = 44;

// One token: a name, an operator or a boolean.
expose fossil NAME: int = 45;
expose fossil GENERIC: int = 46;
expose fossil IDENT_PATTERN: int = 47;
expose fossil BINDING: int = 48;
expose fossil FIELD_PATTERN: int = 49;
expose fossil IDENT: int = 50;
expose fossil FIELD_ACCESS: int = 51;
expose fossil METHOD: int = 52;
expose fossil STRUCT: int = 53;
expose fossil FIELD_VALUE: int = 54;
expose fossil NAMED_ARGUMENT: int = 55;
expose fossil REGION_REF: int = 56;
expose fossil MUT_REGION_REF: int = 57;
expose fossil BOOL: int = 58;
expose fossil BINARY: int = 59;
expose fossil UNARY: int = 60;

// Literals.
expose fossil INT: int = 61;
expose fossil FLOAT: int = 62;
expose fossil LENGTH: int = 63;
expose fossil DURATION: int = 64;
expose fossil COLOR: int = 65;
expose fossil STR: int = 66;
expose fossil CHAR: int = 67;

// Neither a name nor a value.
expose fossil LIST: int = 68;
expose fossil WILDCARD: int = 69;
expose fossil LITERAL_PATTERN: int = 70;
expose fossil TUPLE_PATTERN: int = 71;
expose fossil MUT_BORROW: int = 72;
expose fossil CALL: int = 73;
expose fossil INDEX: int = 74;
expose fossil TRY: int = 75;
expose fossil ARRAY: int = 76;
expose fossil RECORD: int = 77;
expose fossil MATCH: int = 78;
expose fossil IF: int = 79;
expose fossil TUPLE: int = 80;
expose fossil RANGE: int = 81;
expose fossil RANGE_INCLUSIVE: int = 82;
expose fossil CLOSURE: int = 83;
expose fossil RETURN_VALUE: int = 84;
expose fossil UNDERSCORE: int = 85;
expose fossil SELF_TYPE: int = 86;
expose fossil REF: int = 87;
expose fossil MUT_REF: int = 88;
expose fossil OWNED: int = 89;
expose fossil SLICE: int = 90;
expose fossil ARRAY_TYPE: int = 91;
expose fossil FN: int = 92;
expose fossil TUPLE_TYPE: int = 93;
expose fossil UNIT: int = 94;

expose rite name(kind: int) -> str {
    return match kind {
        0 => "None",
        1 => "DeriveCopy",
        2 => "Expose",
        3 => "Impl",
        4 => "SurfaceBody",
        5 => "When",
        6 => "Block",
        7 => "Tail",
        8 => "Unpack",
        9 => "MutUnpack",
        10 => "Return",
        11 => "Break",
        12 => "Continue",
        13 => "While",
        14 => "Control",
        15 => "Expression",
        16 => "Arm",
        17 => "Rite",
        18 => "ExternC",
        19 => "Culture",
        20 => "Tissue",
        21 => "Field",
        22 => "Enum",
        23 => "Variant",
        24 => "TypeAlias",
        25 => "Graft",
        26 => "GraftRite",
        27 => "Fossil",
        28 => "Vessel",
        29 => "MutVessel",
        30 => "TokenVariant",
        31 => "Surface",
        32 => "Element",
        33 => "Derived",
        34 => "Ambient",
        35 => "Param",
        36 => "For",
        37 => "Import",
        38 => "Token",
        39 => "Property",
        40 => "Style",
        41 => "VariantPattern",
        42 => "StructPattern",
        43 => "Path",
        44 => "Named",
        45 => "Name",
        46 => "Generic",
        47 => "IdentPattern",
        48 => "Binding",
        49 => "FieldPattern",
        50 => "Ident",
        51 => "FieldAccess",
        52 => "Method",
        53 => "Struct",
        54 => "FieldValue",
        55 => "NamedArgument",
        56 => "RegionRef",
        57 => "MutRegionRef",
        58 => "Bool",
        59 => "Binary",
        60 => "Unary",
        61 => "Int",
        62 => "Float",
        63 => "Length",
        64 => "Duration",
        65 => "Color",
        66 => "Str",
        67 => "Char",
        68 => "List",
        69 => "Wildcard",
        70 => "LiteralPattern",
        71 => "TuplePattern",
        72 => "MutBorrow",
        73 => "Call",
        74 => "Index",
        75 => "Try",
        76 => "Array",
        77 => "Record",
        78 => "Match",
        79 => "If",
        80 => "Tuple",
        81 => "Range",
        82 => "RangeInclusive",
        83 => "Closure",
        84 => "ReturnValue",
        85 => "Underscore",
        86 => "Named Self",
        87 => "Ref",
        88 => "MutRef",
        89 => "Owned",
        90 => "Slice",
        91 => "ArrayType",
        92 => "Fn",
        93 => "TupleType",
        94 => "Unit",
        _ => "unknown node",
    };
}

expose rite create() -> Vec[int] {
    vessel mut tree = Vec::new();
    for _ in 0..HEADER {
        tree.push(0);
    }
    return tree;
}

expose rite add(tree: &mut Vec[int], kind: int, first: int, last: int, detail: int, children: &Vec[int]) -> int {
    vessel node = tree.len();
    tree.push(kind);
    tree.push(first);
    tree.push(last);
    tree.push(detail);
    tree.push(children.len());
    for i in 0..children.len() {
        tree.push(children[i]);
    }
    return node;
}

// Faults form a list in the same vector: fault, token, expected kind, next.
expose rite add_fault(tree: &mut Vec[int], fault: int, at: int, expected: int) {
    vessel entry = tree.len();
    tree.push(fault);
    tree.push(at);
    tree.push(expected);
    tree.push(NONE);
    if tree[FIRST_FAULT] == NONE {
        tree[FIRST_FAULT] = entry;
    } else {
        vessel last = tree[LAST_FAULT];
        tree[last + 3] = entry;
    }
    tree[LAST_FAULT] = entry;
}

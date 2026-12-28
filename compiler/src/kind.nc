// Token kinds, in the order of TokenKind in crates/necrosis_syntax/src/token.rs.

expose fossil IDENT: int = 0;
expose fossil INT: int = 1;
expose fossil FLOAT: int = 2;
expose fossil STR: int = 3;
expose fossil CHAR: int = 4;
expose fossil LIFETIME: int = 5;
expose fossil COLOR: int = 6;
expose fossil LENGTH: int = 7;
expose fossil DURATION: int = 8;
expose fossil DOC: int = 9;
expose fossil EOF: int = 10;
expose fossil RITE: int = 11;
expose fossil CULTURE: int = 12;
expose fossil EXTERN: int = 13;
expose fossil VESSEL: int = 14;
expose fossil MUT: int = 15;
expose fossil TISSUE: int = 16;
expose fossil GRAFT: int = 17;
expose fossil EXPOSE: int = 18;
expose fossil FOSSIL: int = 19;
expose fossil SURFACE: int = 20;
expose fossil TOKEN: int = 21;
expose fossil DERIVED: int = 22;
expose fossil AMBIENT: int = 23;
expose fossil WHEN: int = 24;
expose fossil IMPL: int = 25;
expose fossil FOR: int = 26;
expose fossil IN: int = 27;
expose fossil WHILE: int = 28;
expose fossil IF: int = 29;
expose fossil ELSE: int = 30;
expose fossil MATCH: int = 31;
expose fossil RETURN: int = 32;
expose fossil BREAK: int = 33;
expose fossil CONTINUE: int = 34;
expose fossil AS: int = 35;
expose fossil TRUE: int = 36;
expose fossil FALSE: int = 37;
expose fossil PLUS: int = 38;
expose fossil MINUS: int = 39;
expose fossil STAR: int = 40;
expose fossil SLASH: int = 41;
expose fossil PERCENT: int = 42;
expose fossil ASSIGN: int = 43;
expose fossil PLUS_PLUS: int = 44;
expose fossil EQ: int = 45;
expose fossil NEQ: int = 46;
expose fossil LT: int = 47;
expose fossil GT: int = 48;
expose fossil LE: int = 49;
expose fossil GE: int = 50;
expose fossil AND_AND: int = 51;
expose fossil OR_OR: int = 52;
expose fossil BANG: int = 53;
expose fossil AMP: int = 54;
expose fossil AMP_MUT: int = 55;
expose fossil TILDE: int = 56;
expose fossil ARROW: int = 57;
expose fossil FAT_ARROW: int = 58;
expose fossil PATH_SEP: int = 59;
expose fossil DOT_DOT: int = 60;
expose fossil DOT_DOT_EQ: int = 61;
expose fossil DOT: int = 62;
expose fossil COMMA: int = 63;
expose fossil SEMI: int = 64;
expose fossil COLON: int = 65;
expose fossil QUESTION: int = 66;
expose fossil LPAREN: int = 67;
expose fossil RPAREN: int = 68;
expose fossil LBRACK: int = 69;
expose fossil RBRACK: int = 70;
expose fossil LBRACE: int = 71;
expose fossil RBRACE: int = 72;
expose fossil PIPE: int = 73;
expose fossil CARET: int = 74;
expose fossil SHL: int = 75;
expose fossil SHR: int = 76;

expose rite name(kind: int) -> str {
    match kind {
        0 => {
            return "Ident";
        },
        1 => {
            return "Int";
        },
        2 => {
            return "Float";
        },
        3 => {
            return "Str";
        },
        4 => {
            return "Char";
        },
        5 => {
            return "Lifetime";
        },
        6 => {
            return "Color";
        },
        7 => {
            return "Length";
        },
        8 => {
            return "Duration";
        },
        9 => {
            return "Doc";
        },
        10 => {
            return "Eof";
        },
        11 => {
            return "Rite";
        },
        12 => {
            return "Culture";
        },
        13 => {
            return "Extern";
        },
        14 => {
            return "Vessel";
        },
        15 => {
            return "Mut";
        },
        16 => {
            return "Tissue";
        },
        17 => {
            return "Graft";
        },
        18 => {
            return "Expose";
        },
        19 => {
            return "Fossil";
        },
        20 => {
            return "Surface";
        },
        21 => {
            return "Token";
        },
        22 => {
            return "Derived";
        },
        23 => {
            return "Ambient";
        },
        24 => {
            return "When";
        },
        25 => {
            return "Impl";
        },
        26 => {
            return "For";
        },
        27 => {
            return "In";
        },
        28 => {
            return "While";
        },
        29 => {
            return "If";
        },
        30 => {
            return "Else";
        },
        31 => {
            return "Match";
        },
        32 => {
            return "Return";
        },
        33 => {
            return "Break";
        },
        34 => {
            return "Continue";
        },
        35 => {
            return "As";
        },
        36 => {
            return "True";
        },
        37 => {
            return "False";
        },
        38 => {
            return "Plus";
        },
        39 => {
            return "Minus";
        },
        40 => {
            return "Star";
        },
        41 => {
            return "Slash";
        },
        42 => {
            return "Percent";
        },
        43 => {
            return "Assign";
        },
        44 => {
            return "PlusPlus";
        },
        45 => {
            return "Eq";
        },
        46 => {
            return "Neq";
        },
        47 => {
            return "Lt";
        },
        48 => {
            return "Gt";
        },
        49 => {
            return "Le";
        },
        50 => {
            return "Ge";
        },
        51 => {
            return "AndAnd";
        },
        52 => {
            return "OrOr";
        },
        53 => {
            return "Bang";
        },
        54 => {
            return "Amp";
        },
        55 => {
            return "AmpMut";
        },
        56 => {
            return "Tilde";
        },
        57 => {
            return "Arrow";
        },
        58 => {
            return "FatArrow";
        },
        59 => {
            return "PathSep";
        },
        60 => {
            return "DotDot";
        },
        61 => {
            return "DotDotEq";
        },
        62 => {
            return "Dot";
        },
        63 => {
            return "Comma";
        },
        64 => {
            return "Semi";
        },
        65 => {
            return "Colon";
        },
        66 => {
            return "Question";
        },
        67 => {
            return "LParen";
        },
        68 => {
            return "RParen";
        },
        69 => {
            return "LBrack";
        },
        70 => {
            return "RBrack";
        },
        71 => {
            return "LBrace";
        },
        72 => {
            return "RBrace";
        },
        73 => {
            return "Pipe";
        },
        74 => {
            return "Caret";
        },
        75 => {
            return "Shl";
        },
        76 => {
            return "Shr";
        },
        _ => {
            return "unknown kind";
        },
    }
}

/// The source text of a keyword or operator. Empty for every other kind.
expose rite spelling(kind: int) -> str {
    return match kind {
        11 => "rite",
        12 => "culture",
        13 => "extern",
        14 => "vessel",
        15 => "mut",
        16 => "tissue",
        17 => "graft",
        18 => "expose",
        19 => "fossil",
        20 => "surface",
        21 => "token",
        22 => "derived",
        23 => "ambient",
        24 => "when",
        25 => "impl",
        26 => "for",
        27 => "in",
        28 => "while",
        29 => "if",
        30 => "else",
        31 => "match",
        32 => "return",
        33 => "break",
        34 => "continue",
        35 => "as",
        36 => "true",
        37 => "false",
        38 => "+",
        39 => "-",
        40 => "*",
        41 => "/",
        42 => "%",
        43 => "=",
        44 => "++",
        45 => "==",
        46 => "!=",
        47 => "<",
        48 => ">",
        49 => "<=",
        50 => ">=",
        51 => "&&",
        52 => "||",
        53 => "!",
        54 => "&",
        55 => "&mut",
        56 => "~",
        57 => "->",
        58 => "=>",
        59 => "::",
        60 => "..",
        61 => "..=",
        62 => ".",
        63 => ",",
        64 => ";",
        65 => ":",
        66 => "?",
        67 => "(",
        68 => ")",
        69 => "[",
        70 => "]",
        71 => "{",
        72 => "}",
        73 => "|",
        74 => "^",
        75 => "<<",
        76 => ">>",
        _ => "",
    };
}

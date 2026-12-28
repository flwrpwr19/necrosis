use necrosis_syntax::{Spanned, SurfaceBody, SurfaceItem, Token, TokenKind as K, Tome, TomeItem};

#[derive(Clone)]
struct Piece<'a> {
    text: &'a str,
    kind: Option<K>,
    offset: u32,
    lines_before: usize,
    start_line: bool,
    compact: Option<bool>,
    suffix: &'static str,
}

impl<'a> Piece<'a> {
    fn new(text: &'a str, kind: Option<K>, offset: u32, gap: &str) -> Self {
        Self {
            text,
            kind,
            offset,
            lines_before: gap.bytes().filter(|b| *b == b'\n').count(),
            start_line: false,
            compact: None,
            suffix: "",
        }
    }
}

// Ordinary comments live in gaps between lexer spans. Scan only those gaps,
// leaving strings, doc comments and all other lexemes opaque.
fn pieces<'a>(source: &'a str, tokens: &[Token]) -> Vec<Piece<'a>> {
    let mut result = Vec::new();
    let mut pos = 0;
    for token in tokens {
        let end = token.span.start as usize;
        loop {
            let rest = &source[pos..end];
            let comment = rest.trim_start();
            let start = end - comment.len();
            if comment.is_empty() {
                if token.kind != K::Eof {
                    let raw = &source[end..token.span.end as usize];
                    result.push(Piece::new(
                        raw.trim_end_matches('\r'),
                        (token.kind != K::Doc).then_some(token.kind),
                        token.span.start,
                        rest,
                    ));
                }
                break;
            }
            let length = if comment.starts_with("//") {
                comment.find('\n').unwrap_or(comment.len())
            } else {
                block_comment_len(comment)
            };
            result.push(Piece::new(
                comment[..length].trim_end_matches('\r'),
                None,
                u32::try_from(start).unwrap_or(u32::MAX),
                &source[pos..start],
            ));
            pos = start + length;
        }
        pos = token.span.end as usize;
    }
    result
}

fn block_comment_len(comment: &str) -> usize {
    let bytes = comment.as_bytes();
    let mut depth = 0;
    let mut at = 0;
    while at + 1 < bytes.len() {
        match &bytes[at..at + 2] {
            b"/*" => depth += 1,
            b"*/" => {
                depth -= 1;
                if depth == 0 {
                    return at + 2;
                }
            }
            _ => {
                at += 1;
                continue;
            }
        }
        at += 2;
    }
    comment.len()
}

pub(super) fn format(source: &str, tokens: &[Token], tome: &Tome) -> String {
    let mut pieces = pieces(source, tokens);
    for item in &tome.items {
        let start = index(&pieces, item.span.start);
        let end = index(&pieces, item.span.end);
        pieces[start].start_line = true;
        mark_item(&mut pieces[start..end], &item.node);
    }
    render(&pieces)
}

fn index(pieces: &[Piece<'_>], offset: u32) -> usize {
    pieces.partition_point(|p| p.offset < offset)
}

fn mark_item(pieces: &mut [Piece<'_>], item: &TomeItem) {
    match item {
        TomeItem::Expose(inner) => mark_item(pieces, &inner.node),
        TomeItem::Surface(decl) => surface(pieces, &decl.body, false),
        TomeItem::Tissue(_) | TomeItem::Enum(_) => {
            if let Some(open) = pieces.iter_mut().find(|p| p.kind == Some(K::LBrace)) {
                open.compact = Some(false);
            }
            if let TomeItem::Enum(decl) = item {
                if let Some(last) = decl.variants.last() {
                    let end = index(pieces, last.span.end);
                    if pieces[end..].iter().find_map(|p| p.kind) == Some(K::RBrace) {
                        pieces[end - 1].suffix = ",";
                    }
                }
            }
        }
        TomeItem::Token(decl) if !decl.variants.is_empty() => {
            let first = index(pieces, decl.variants[0].span.start);
            if let Some(open) = pieces[..first]
                .iter_mut()
                .rfind(|p| p.kind == Some(K::LBrace))
            {
                open.compact = Some(decl.variants.len() == 1);
            }
        }
        _ => {}
    }
}

fn property(item: &Spanned<SurfaceItem>) -> bool {
    matches!(item.node, SurfaceItem::Property(_))
}

fn surface(pieces: &mut [Piece<'_>], body: &SurfaceBody, nested: bool) {
    let open = index(pieces, body.span.start);
    let compact = nested && body.items.len() == 1 && property(&body.items[0]);
    pieces[open].compact = Some(compact);
    // A same-line comment belongs to the preceding item. Standalone comments
    // travel with the following item when moving a property ahead of a child.
    let mut groups = Vec::new();
    let mut previous_end = open + 1;
    for item in &body.items {
        let start = index(pieces, item.span.start);
        let end = index(pieces, item.span.end);
        let mut leading = start;
        while leading > previous_end && pieces[leading - 1].kind.is_none() {
            leading -= 1;
        }
        while leading < start && pieces[leading].lines_before == 0 {
            leading += 1;
        }
        groups.push((leading, end));
        previous_end = end;
    }
    for (item, &(leading, end)) in body.items.iter().zip(&groups) {
        if !compact {
            pieces[leading].start_line = true;
        }
        match &item.node {
            SurfaceItem::Element(el) => {
                if let Some(inner) = &el.body {
                    surface(&mut pieces[leading..end], inner, true);
                }
            }
            SurfaceItem::When(el) => surface(&mut pieces[leading..end], &el.body, true),
            SurfaceItem::Ambient(el) => surface(&mut pieces[leading..end], &el.body, true),
            SurfaceItem::Property(_) => {
                let last = &mut pieces[end - 1];
                match last.kind {
                    Some(K::Comma) => {
                        last.kind = Some(K::Semi);
                        last.text = ";";
                    }
                    Some(K::Semi) => {}
                    _ => last.suffix = ";",
                }
            }
            _ => {}
        }
    }
    // Declarations and conditional/ambient regions delimit runs. Moving a
    // property across one could change the bindings visible to its value.
    // An element named `style` becomes a style clause if moved directly
    // behind a different element. Keep its enclosing sequence unambiguous.
    if body
        .items
        .iter()
        .any(|item| matches!(&item.node, SurfaceItem::Element(element) if element.name == "style"))
    {
        return;
    }
    let mut end_of_body = previous_end;
    while end_of_body < pieces.len()
        && pieces[end_of_body].kind.is_none()
        && pieces[end_of_body].lines_before == 0
    {
        end_of_body += 1;
    }
    let mut first = 0;
    while first < groups.len() {
        let mut end = first;
        while end < groups.len()
            && matches!(
                body.items[end].node,
                SurfaceItem::Property(_) | SurfaceItem::Element(_)
            )
        {
            end += 1;
        }
        if end > first
            && body.items[first..end]
                .windows(2)
                .any(|pair| !property(&pair[0]) && property(&pair[1]))
        {
            let boundary = |i: usize| groups.get(i).map_or(end_of_body, |group| group.0);
            let mut ordered = Vec::new();
            for props in [true, false] {
                for i in first..end {
                    if property(&body.items[i]) == props {
                        ordered.extend_from_slice(&pieces[boundary(i)..boundary(i + 1)]);
                    }
                }
            }
            pieces[boundary(first)..boundary(end)].clone_from_slice(&ordered);
        }
        first = end + 1;
    }
}

fn ends_value(kind: Option<K>) -> bool {
    matches!(
        kind,
        Some(
            K::Ident
                | K::Int
                | K::Float
                | K::Str
                | K::Char
                | K::Length
                | K::Duration
                | K::Color
                | K::True
                | K::False
                | K::RParen
                | K::RBrack
                | K::RBrace
                | K::Question
        )
    )
}

fn space_before(prev: Option<K>, next: Option<K>, prefix: bool) -> bool {
    if prev == Some(K::LBrace) && next == Some(K::RBrace) {
        return false;
    }
    if next.is_none() {
        return true;
    }
    if matches!(
        next,
        Some(
            K::RParen
                | K::RBrack
                | K::Comma
                | K::Semi
                | K::Colon
                | K::Question
                | K::Dot
                | K::PathSep
                | K::DotDot
                | K::DotDotEq
        )
    ) || matches!(
        prev,
        Some(K::LParen | K::LBrack | K::PathSep | K::Dot | K::DotDot | K::DotDotEq)
    ) {
        return false;
    }
    if prefix {
        // Juxtaposing two ampersands would produce the logical AND token.
        return prev == Some(K::Amp) && matches!(next, Some(K::Amp | K::AmpMut | K::Mut));
    }
    !(matches!(next, Some(K::LParen | K::LBrack)) && ends_value(prev))
}

#[derive(Clone, Copy)]
struct Frame {
    kind: K,
    expanded: bool,
}

fn render(pieces: &[Piece<'_>]) -> String {
    let mut out = String::new();
    let mut frames = Vec::<Frame>::new();
    let mut indent = 0usize;
    let mut prev = None;
    let mut prefix = false;
    let mut prev_code = None;
    let mut prev_line_comment = false;
    let mut closed_block = false;
    for (i, p) in pieces.iter().enumerate() {
        let top = frames.last().copied();
        let expanded = top.is_some_and(|frame| frame.expanded);
        let close = matches!(p.kind, Some(K::RParen | K::RBrack | K::RBrace));
        if close && expanded {
            indent = indent.saturating_sub(1);
        }
        let trailing_comment = p.kind.is_none() && p.lines_before == 0 && !p.start_line;
        let after_statement = match prev {
            Some(K::Semi) => top.map_or(true, |frame| frame.expanded),
            Some(K::Comma | K::LBrace) => expanded,
            _ => false,
        };
        let newline = !out.is_empty()
            && (prev_line_comment
                || p.start_line
                || (p.kind.is_none() && p.lines_before > 0)
                || (closed_block && p.kind == Some(K::Amp) && p.lines_before > 0)
                || (!trailing_comment
                    && (after_statement
                        || (close && expanded)
                        || (closed_block
                            && matches!(
                                p.kind,
                                Some(
                                    K::Ident
                                        | K::Vessel
                                        | K::Rite
                                        | K::If
                                        | K::Return
                                        | K::Match
                                        | K::While
                                        | K::For
                                        | K::Break
                                        | K::Continue
                                )
                            )))));
        if newline {
            out.push('\n');
            if p.lines_before > 1 && prev != Some(K::LBrace) && !close {
                out.push('\n');
            }
            for _ in 0..indent {
                out.push_str("    ");
            }
        } else if !out.is_empty() && space_before(prev, p.kind, prefix) {
            out.push(' ');
        }
        out.push_str(p.text);
        out.push_str(p.suffix);
        let after_block = std::mem::replace(&mut closed_block, false);
        if close {
            closed_block = frames
                .pop()
                .is_some_and(|frame| frame.kind == K::LBrace && frame.expanded);
        } else if let Some(kind @ (K::LParen | K::LBrack | K::LBrace)) = p.kind {
            let next = pieces.get(i + 1).and_then(|p| p.kind);
            let record =
                next == Some(K::Ident) && pieces.get(i + 2).and_then(|p| p.kind) == Some(K::Colon);
            let expanded =
                kind == K::LBrace && next != Some(K::RBrace) && !p.compact.unwrap_or(record);
            if expanded {
                indent += 1;
            }
            frames.push(Frame { kind, expanded });
        }
        prefix = matches!(p.kind, Some(K::Bang | K::Tilde))
            || (matches!(p.kind, Some(K::Amp | K::Minus | K::Star)) && !ends_value(prev_code))
            // `}` then `&` on a new line starts a reference.
            || (p.kind == Some(K::Amp) && after_block && p.lines_before > 0);
        prev_line_comment = p.kind.is_none()
            && (p.text.starts_with("//")
                || pieces.get(i + 1).is_some_and(|next| next.lines_before > 0));
        prev = p.kind;
        if p.kind.is_some() {
            prev_code = p.kind;
        }
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

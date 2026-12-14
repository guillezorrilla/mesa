//! parse/parser.ts: builds the concrete syntax tree from the lexemes, and the line starts the
//! LineCounter records as it goes (`onNewLine`), in the order yaml records them.

#![forbid(unsafe_code)]

use crate::cst::{Item, St, Token, Ty, includes, token_type};
use crate::lexer::Lexer;

fn find_non_empty_index(list: &[St]) -> isize {
    list.iter()
        .position(|st| !matches!(st.ty, Ty::Space | Ty::Comment | Ty::Newline))
        .map_or(-1, |i| i as isize)
}

/// `getPrevProps(parent)`.
fn get_prev_props(parent: Option<&mut Token>) -> Option<&mut Vec<St>> {
    match parent? {
        Token::Document { start, .. } => Some(start),
        Token::BlockMap { items, .. } => {
            let it = items.last_mut()?;
            Some(match &mut it.sep {
                Some(sep) => sep,
                None => &mut it.start,
            })
        }
        Token::BlockSeq { items, .. } => Some(&mut items.last_mut()?.start),
        _ => None,
    }
}

/// `getFirstKeyStartProps(prev)`: splices the trailing props off `prev`.
fn get_first_key_start_props(prev: Option<&mut Vec<St>>) -> Vec<St> {
    let Some(prev) = prev else { return Vec::new() };
    if prev.is_empty() {
        return Vec::new();
    }
    let mut i = prev.len() as isize;
    loop {
        i -= 1;
        if i < 0 {
            break;
        }
        if matches!(
            prev[i as usize].ty,
            Ty::DocStart | Ty::ExplicitKeyInd | Ty::MapValueInd | Ty::SeqItemInd | Ty::Newline
        ) {
            break;
        }
    }
    let mut i = (i + 1) as usize;
    while i < prev.len() && prev[i].ty == Ty::Space {
        i += 1;
    }
    prev.split_off(i)
}

fn fix_flow_seq_items(fc: &mut Token) {
    let Token::Flow { start, items, .. } = fc else {
        return;
    };
    if start.ty != Ty::FlowSeqStart {
        return;
    }
    for it in items {
        let Some(sep) = &it.sep else { continue };
        if it.value.is_none()
            && !includes(&it.start, Ty::ExplicitKeyInd)
            && !includes(sep, Ty::MapValueInd)
        {
            if it.key.is_some() {
                it.value = it.key.take();
            }
            it.key = None;
            let sep = it.sep.take().unwrap_or_default();
            match it.value.as_deref_mut() {
                Some(v @ (Token::FlowScalar { .. } | Token::Flow { .. })) => match v {
                    Token::FlowScalar { end: Some(end), .. } | Token::Flow { end, .. } => {
                        end.extend(sep)
                    }
                    Token::FlowScalar { end, .. } => *end = Some(sep),
                    _ => {}
                },
                _ => it.start.extend(sep),
            }
        }
    }
}

/// What a handler leaves for `step` to do once the top token is back on the stack.
enum Then {
    Done,
    Push(Token),
    PopStep,
    Pop(Option<Token>),
    /// Replace the top with a block map whose one item has the top as its key.
    Wrap(Vec<St>, Vec<St>),
    /// Pop the top and every flow collection under it.
    PopFlows,
}

pub struct Parser<'a> {
    b: &'a [u16],
    at_new_line: bool,
    at_scalar: bool,
    indent: i64,
    offset: usize,
    on_key_line: bool,
    stack: Vec<Token>,
    src: (usize, usize),
    ty: Ty,
    pub out: Vec<Token>,
    pub line_starts: Vec<usize>,
}

impl<'a> Parser<'a> {
    /// Parses the buffer `b` (see `lexer::buffer`) whose input is `n` code units long.
    pub fn parse(b: &'a [u16], n: usize) -> Parser<'a> {
        let mut p = Parser {
            b,
            at_new_line: true,
            at_scalar: false,
            indent: 0,
            offset: 0,
            on_key_line: false,
            stack: Vec::new(),
            src: (0, 0),
            ty: Ty::Newline,
            out: Vec::new(),
            line_starts: vec![0],
        };
        for lexeme in Lexer::lex(b, n) {
            p.next(lexeme);
        }
        while !p.stack.is_empty() {
            p.pop(None);
        }
        p
    }

    fn st(&self) -> St {
        St {
            ty: self.ty,
            offset: self.offset,
            indent: self.indent,
            src: self.src,
        }
    }

    fn source(&self) -> &'a [u16] {
        &self.b[self.src.0..self.src.1]
    }

    fn next(&mut self, src: (usize, usize)) {
        self.src = src;
        let len = src.1 - src.0;
        if self.at_scalar {
            self.at_scalar = false;
            self.step();
            self.offset += len;
            return;
        }
        match token_type(self.source()) {
            None => {
                let message = format!(
                    "Not a YAML token: {}",
                    String::from_utf16_lossy(self.source())
                );
                self.pop(Some(Token::Error {
                    offset: self.offset,
                    message,
                    src,
                }));
                self.offset += len;
            }
            Some(Ty::Scalar) => {
                self.at_new_line = false;
                self.at_scalar = true;
                self.ty = Ty::Scalar;
            }
            Some(ty) => {
                self.ty = ty;
                self.step();
                match ty {
                    Ty::Newline => {
                        self.at_new_line = true;
                        self.indent = 0;
                        self.line_starts.push(self.offset + len);
                    }
                    Ty::Space => {
                        if self.at_new_line && self.source()[0] == u16::from(b' ') {
                            self.indent += len as i64;
                        }
                    }
                    Ty::ExplicitKeyInd | Ty::MapValueInd | Ty::SeqItemInd => {
                        if self.at_new_line {
                            self.indent += len as i64;
                        }
                    }
                    Ty::DocMode | Ty::FlowErrorEnd => return,
                    _ => self.at_new_line = false,
                }
                self.offset += len;
            }
        }
    }

    fn step(&mut self) {
        let top_is_doc_end = matches!(self.stack.last(), Some(Token::DocEnd { .. }));
        if self.ty == Ty::DocEnd && !top_is_doc_end {
            while !self.stack.is_empty() {
                self.pop(None);
            }
            self.stack.push(Token::DocEnd {
                offset: self.offset,
                src: self.src,
                end: None,
            });
            return;
        }
        let Some(mut top) = self.stack.pop() else {
            return self.stream();
        };
        let then = match &top {
            Token::Document { .. } => self.document(&mut top),
            Token::FlowScalar { .. } => self.scalar(&mut top),
            Token::BlockScalar { .. } => self.block_scalar(&mut top),
            Token::BlockMap { .. } => self.block_map(&mut top),
            Token::BlockSeq { .. } => self.block_sequence(&mut top),
            Token::Flow { .. } => self.flow_collection(&mut top),
            Token::DocEnd { .. } => self.document_end(&mut top),
            _ => Then::Pop(None),
        };
        match then {
            Then::Wrap(start, sep) => {
                let (offset, indent) = (top.offset(), top.indent().unwrap_or(0));
                self.stack.push(Token::BlockMap {
                    offset,
                    indent,
                    items: vec![Item {
                        start,
                        key: Some(Box::new(top)),
                        sep: Some(sep),
                        ..Item::default()
                    }],
                });
                self.on_key_line = true;
            }
            then => {
                self.stack.push(top);
                match then {
                    Then::Done | Then::Wrap(..) => {}
                    Then::Push(t) => self.stack.push(t),
                    Then::PopStep => {
                        self.pop(None);
                        self.step();
                    }
                    Then::Pop(err) => self.pop(err),
                    Then::PopFlows => loop {
                        self.pop(None);
                        if !matches!(self.stack.last(), Some(Token::Flow { .. })) {
                            break;
                        }
                    },
                }
            }
        }
    }

    fn pop(&mut self, error: Option<Token>) {
        let token = match error {
            Some(e) => e,
            None => match self.stack.pop() {
                Some(t) => t,
                None => {
                    self.out.push(Token::Error {
                        offset: self.offset,
                        message: "Tried to pop an empty stack".into(),
                        src: (0, 0),
                    });
                    return;
                }
            },
        };
        let Some(top) = self.stack.last_mut() else {
            self.out.push(token);
            return;
        };
        let mut token = token;
        match &mut token {
            Token::BlockScalar { indent, .. } => *indent = top.indent().unwrap_or(0),
            Token::Flow { indent, .. } if matches!(top, Token::Document { .. }) => *indent = 0,
            _ => {}
        }
        if matches!(token, Token::Flow { .. }) {
            fix_flow_seq_items(&mut token);
        }
        // Trailing empty lines of a block collection move up to its parent.
        let split = |token: &mut Token| -> Option<Vec<St>> {
            let (Token::BlockMap { items, indent, .. } | Token::BlockSeq { items, indent, .. }) =
                token
            else {
                return None;
            };
            let last = items.last()?;
            let moves = last.sep.is_none()
                && last.value.is_none()
                && !last.start.is_empty()
                && find_non_empty_index(&last.start) == -1
                && (*indent == 0
                    || last
                        .start
                        .iter()
                        .all(|st| st.ty != Ty::Comment || st.indent < *indent));
            moves.then(|| items.pop().map(|it| it.start)).flatten()
        };
        let moved = match top {
            Token::Document { value, end, .. } => {
                let moved = split(&mut token);
                *value = Some(Box::new(token));
                if let Some(m) = moved {
                    *end = Some(m);
                }
                return;
            }
            Token::BlockScalar { props, .. } => {
                props.push(token);
                return;
            }
            Token::BlockMap { items, .. } => {
                let it = items.last_mut().expect("block map item"); // INFALLIBLE: a block map token always holds an item, as in parser.ts
                if it.value.is_some() {
                    items.push(Item {
                        key: Some(Box::new(token)),
                        sep: Some(Vec::new()),
                        ..Item::default()
                    });
                    self.on_key_line = true;
                    return;
                } else if it.sep.is_some() {
                    let moved = split(&mut token);
                    it.value = Some(Box::new(token));
                    moved
                } else {
                    it.key = Some(Box::new(token));
                    it.sep = Some(Vec::new());
                    self.on_key_line = !it.explicit_key;
                    return;
                }
            }
            Token::BlockSeq { items, .. } => {
                let moved = split(&mut token);
                let it = items.last_mut().expect("block seq item"); // INFALLIBLE: a block sequence token always holds an item, as in parser.ts
                if it.value.is_some() {
                    items.push(Item {
                        value: Some(Box::new(token)),
                        ..Item::default()
                    });
                } else {
                    it.value = Some(Box::new(token));
                }
                moved
            }
            Token::Flow { items, .. } => {
                match items.last_mut() {
                    Some(it) if it.value.is_none() => {
                        if it.sep.is_some() {
                            it.value = Some(Box::new(token));
                        } else {
                            it.key = Some(Box::new(token));
                            it.sep = Some(Vec::new());
                        }
                    }
                    _ => items.push(Item {
                        key: Some(Box::new(token)),
                        sep: Some(Vec::new()),
                        ..Item::default()
                    }),
                }
                return;
            }
            _ => {
                self.pop(None);
                self.pop(Some(token));
                return;
            }
        };
        if let Some(start) = moved
            && let Some(Token::BlockMap { items, .. } | Token::BlockSeq { items, .. }) =
                self.stack.last_mut()
        {
            items.push(Item::start(start));
        }
    }

    fn stream(&mut self) {
        match self.ty {
            Ty::DirectiveLine => self.out.push(Token::Src(St {
                ty: Ty::Directive,
                ..self.st()
            })),
            Ty::ByteOrderMark | Ty::Space | Ty::Comment | Ty::Newline => {
                self.out.push(Token::Src(self.st()))
            }
            Ty::DocMode | Ty::DocStart => {
                let mut start = Vec::new();
                if self.ty == Ty::DocStart {
                    start.push(self.st());
                }
                self.stack.push(Token::Document {
                    offset: self.offset,
                    start,
                    value: None,
                    end: None,
                });
            }
            ty => self.out.push(Token::Error {
                offset: self.offset,
                message: format!("Unexpected {} token in YAML stream", ty.name()),
                src: self.src,
            }),
        }
    }

    fn document(&mut self, doc: &mut Token) -> Then {
        let Token::Document { start, value, .. } = doc else {
            unreachable!() // INFALLIBLE: the caller passes a document token
        };
        if value.is_some() {
            return self.line_end(doc);
        }
        match self.ty {
            Ty::DocStart => {
                if find_non_empty_index(start) != -1 {
                    return Then::PopStep;
                }
                start.push(self.st());
                return Then::Done;
            }
            Ty::Anchor | Ty::Tag | Ty::Space | Ty::Comment | Ty::Newline => {
                start.push(self.st());
                return Then::Done;
            }
            _ => {}
        }
        match self.start_block_value(Some(doc)) {
            Some(bv) => Then::Push(bv),
            None => {
                self.out.push(Token::Error {
                    offset: self.offset,
                    message: format!("Unexpected {} token in YAML document", self.ty.name()),
                    src: self.src,
                });
                Then::Done
            }
        }
    }

    fn scalar(&mut self, scalar: &mut Token) -> Then {
        if self.ty == Ty::MapValueInd {
            let start = get_first_key_start_props(get_prev_props(self.stack.last_mut()));
            let Token::FlowScalar { end, .. } = scalar else {
                unreachable!() // INFALLIBLE: the caller passes a flow scalar token
            };
            let sep = match end.take() {
                Some(mut sep) => {
                    sep.push(self.st());
                    sep
                }
                None => vec![self.st()],
            };
            Then::Wrap(start, sep)
        } else {
            self.line_end(scalar)
        }
    }

    fn block_scalar(&mut self, scalar: &mut Token) -> Then {
        let Token::BlockScalar { props, src, .. } = scalar else {
            unreachable!() // INFALLIBLE: the caller passes a block scalar token
        };
        match self.ty {
            Ty::Space | Ty::Comment | Ty::Newline => {
                props.push(Token::Src(self.st()));
                Then::Done
            }
            Ty::Scalar => {
                *src = self.src;
                // block-scalar source includes trailing newline
                self.at_new_line = true;
                self.indent = 0;
                self.add_new_lines();
                Then::Pop(None)
            }
            _ => Then::PopStep,
        }
    }

    fn add_new_lines(&mut self) {
        let (s, e) = self.src;
        for i in s..e {
            if self.b[i] == u16::from(b'\n') {
                self.line_starts.push(self.offset + (i - s) + 1);
            }
        }
    }

    fn at_indented_comment(&self, start: &[St], indent: i64) -> bool {
        self.ty == Ty::Comment
            && self.indent > indent
            && start
                .iter()
                .all(|st| matches!(st.ty, Ty::Newline | Ty::Space))
    }

    fn block_map(&mut self, map: &mut Token) -> Then {
        let st = self.st();
        let ty = self.ty;
        let self_indent = self.indent;
        let Token::BlockMap {
            items,
            indent: map_indent,
            ..
        } = map
        else {
            unreachable!() // INFALLIBLE: the caller passes a block map token
        };
        let map_indent = *map_indent;
        let n = items.len();
        match ty {
            Ty::Newline => {
                self.on_key_line = false;
                let it = &mut items[n - 1];
                if let Some(v) = &mut it.value {
                    match v.end_list() {
                        Some(end) if end.last().is_some_and(|l| l.ty == Ty::Comment) => {
                            end.push(st)
                        }
                        _ => items.push(Item::start(vec![st])),
                    }
                } else if let Some(sep) = &mut it.sep {
                    sep.push(st);
                } else {
                    it.start.push(st);
                }
                return Then::Done;
            }
            Ty::Space | Ty::Comment => {
                let it = &items[n - 1];
                if it.value.is_some() {
                    items.push(Item::start(vec![st]));
                } else if it.sep.is_some() {
                    items[n - 1].sep.as_mut().unwrap().push(st); // INFALLIBLE: it.sep.is_some() just checked it
                } else {
                    if self.at_indented_comment(&it.start, map_indent) && n >= 2 {
                        let start = items[n - 1].start.clone();
                        if let Some(end) =
                            items[n - 2].value.as_deref_mut().and_then(Token::end_list)
                        {
                            end.extend(start);
                            end.push(st);
                            items.pop();
                            return Then::Done;
                        }
                    }
                    items[n - 1].start.push(st);
                }
                return Then::Done;
            }
            _ => {}
        }
        if self_indent >= map_indent {
            let at_map_indent = !self.on_key_line && self_indent == map_indent;
            let it = &mut items[n - 1];
            let at_next_item =
                at_map_indent && (it.sep.is_some() || it.explicit_key) && ty != Ty::SeqItemInd;
            // For empty nodes, assign newline-separated not indented empty tokens to following node
            let mut start = Vec::new();
            if at_next_item
                && it.value.is_none()
                && let Some(sep) = &mut it.sep
            {
                let mut nl = Vec::new();
                for (i, st) in sep.iter().enumerate() {
                    match st.ty {
                        Ty::Newline => nl.push(i),
                        Ty::Space => {}
                        Ty::Comment => {
                            if st.indent > map_indent {
                                nl.clear();
                            }
                        }
                        _ => nl.clear(),
                    }
                }
                if nl.len() >= 2 {
                    start = sep.split_off(nl[1]);
                }
            }
            match ty {
                Ty::Anchor | Ty::Tag => {
                    if at_next_item || it.value.is_some() {
                        start.push(st);
                        items.push(Item::start(start));
                        self.on_key_line = true;
                    } else if let Some(sep) = &mut it.sep {
                        sep.push(st);
                    } else {
                        it.start.push(st);
                    }
                    return Then::Done;
                }
                Ty::ExplicitKeyInd => {
                    let mut then = Then::Done;
                    if it.sep.is_none() && !it.explicit_key {
                        it.start.push(st);
                        it.explicit_key = true;
                    } else if at_next_item || it.value.is_some() {
                        start.push(st);
                        items.push(Item {
                            start,
                            explicit_key: true,
                            ..Item::default()
                        });
                    } else {
                        then = Then::Push(Token::BlockMap {
                            offset: self.offset,
                            indent: self_indent,
                            items: vec![Item {
                                start: vec![st],
                                explicit_key: true,
                                ..Item::default()
                            }],
                        });
                    }
                    self.on_key_line = true;
                    return then;
                }
                Ty::MapValueInd => {
                    let mut then = Then::Done;
                    let new_map =
                        |start: Vec<St>, key: Option<Box<Token>>, sep: Vec<St>| Token::BlockMap {
                            offset: st.offset,
                            indent: self_indent,
                            items: vec![Item {
                                start,
                                key,
                                sep: Some(sep),
                                ..Item::default()
                            }],
                        };
                    if it.explicit_key {
                        if it.sep.is_none() {
                            if includes(&it.start, Ty::Newline) {
                                it.key = None;
                                it.sep = Some(vec![st]);
                            } else {
                                let start = get_first_key_start_props(Some(&mut it.start));
                                then = Then::Push(new_map(start, None, vec![st]));
                            }
                        } else if it.value.is_some() {
                            items.push(Item {
                                key: None,
                                sep: Some(vec![st]),
                                ..Item::default()
                            });
                        } else if it
                            .sep
                            .as_ref()
                            .is_some_and(|s| includes(s, Ty::MapValueInd))
                        {
                            then = Then::Push(new_map(start, None, vec![st]));
                        } else if it.key.as_deref().is_some_and(Token::is_flow)
                            && !it.sep.as_ref().is_some_and(|s| includes(s, Ty::Newline))
                        {
                            let start = get_first_key_start_props(Some(&mut it.start));
                            let key = it.key.take();
                            let mut sep = it.sep.take().unwrap(); // INFALLIBLE: an earlier branch took the item with no sep
                            sep.push(st);
                            then = Then::Push(new_map(start, key, sep));
                        } else if !start.is_empty() {
                            // Not actually at next item
                            let sep = it.sep.as_mut().unwrap(); // INFALLIBLE: an earlier branch took the item with no sep
                            sep.extend(start);
                            sep.push(st);
                        } else {
                            it.sep.as_mut().unwrap().push(st); // INFALLIBLE: an earlier branch took the item with no sep
                        }
                    } else if it.sep.is_none() {
                        it.key = None;
                        it.sep = Some(vec![st]);
                    } else if it.value.is_some() || at_next_item {
                        items.push(Item {
                            start,
                            key: None,
                            sep: Some(vec![st]),
                            ..Item::default()
                        });
                    } else if it
                        .sep
                        .as_ref()
                        .is_some_and(|s| includes(s, Ty::MapValueInd))
                    {
                        then = Then::Push(new_map(Vec::new(), None, vec![st]));
                    } else {
                        it.sep.as_mut().unwrap().push(st); // INFALLIBLE: an earlier branch took the item with no sep
                    }
                    self.on_key_line = true;
                    return then;
                }
                Ty::Alias | Ty::Scalar | Ty::SingleQuotedScalar | Ty::DoubleQuotedScalar => {
                    let fs = self.flow_scalar();
                    let Token::BlockMap { items, .. } = map else {
                        unreachable!() // INFALLIBLE: the caller passes a block map token
                    };
                    let it = &mut items[n - 1];
                    if at_next_item || it.value.is_some() {
                        items.push(Item {
                            start,
                            key: Some(Box::new(fs)),
                            sep: Some(Vec::new()),
                            ..Item::default()
                        });
                        self.on_key_line = true;
                    } else if it.sep.is_some() {
                        return Then::Push(fs);
                    } else {
                        it.key = Some(Box::new(fs));
                        it.sep = Some(Vec::new());
                        self.on_key_line = true;
                    }
                    return Then::Done;
                }
                _ => {
                    if let Some(bv) = self.start_block_value(Some(map)) {
                        let Token::BlockMap { items, .. } = map else {
                            unreachable!() // INFALLIBLE: the caller passes a block map token
                        };
                        let it = &items[items.len() - 1];
                        if matches!(bv, Token::BlockSeq { .. }) {
                            if !it.explicit_key
                                && it
                                    .sep
                                    .as_ref()
                                    .is_some_and(|sep| !includes(sep, Ty::Newline))
                            {
                                return Then::Pop(Some(Token::Error {
                                    offset: self.offset,
                                    message: "Unexpected block-seq-ind on same line with key"
                                        .into(),
                                    src: self.src,
                                }));
                            }
                        } else if at_map_indent {
                            items.push(Item::start(start));
                        }
                        return Then::Push(bv);
                    }
                }
            }
        }
        Then::PopStep
    }

    fn block_sequence(&mut self, seq: &mut Token) -> Then {
        let st = self.st();
        let Token::BlockSeq {
            items,
            indent: seq_indent,
            ..
        } = seq
        else {
            unreachable!() // INFALLIBLE: the caller passes a block sequence token
        };
        let seq_indent = *seq_indent;
        let n = items.len();
        match self.ty {
            Ty::Newline => {
                let it = &mut items[n - 1];
                if let Some(v) = &mut it.value {
                    match v.end_list() {
                        Some(end) if end.last().is_some_and(|l| l.ty == Ty::Comment) => {
                            end.push(st)
                        }
                        _ => items.push(Item::start(vec![st])),
                    }
                } else {
                    it.start.push(st);
                }
                return Then::Done;
            }
            Ty::Space | Ty::Comment => {
                if items[n - 1].value.is_some() {
                    items.push(Item::start(vec![st]));
                } else {
                    if self.at_indented_comment(&items[n - 1].start, seq_indent) && n >= 2 {
                        let start = items[n - 1].start.clone();
                        if let Some(end) =
                            items[n - 2].value.as_deref_mut().and_then(Token::end_list)
                        {
                            end.extend(start);
                            end.push(st);
                            items.pop();
                            return Then::Done;
                        }
                    }
                    items[n - 1].start.push(st);
                }
                return Then::Done;
            }
            Ty::Anchor | Ty::Tag => {
                if !(items[n - 1].value.is_some() || self.indent <= seq_indent) {
                    items[n - 1].start.push(st);
                    return Then::Done;
                }
            }
            Ty::SeqItemInd if self.indent == seq_indent => {
                let it = &mut items[n - 1];
                if it.value.is_some() || includes(&it.start, Ty::SeqItemInd) {
                    items.push(Item::start(vec![st]));
                } else {
                    it.start.push(st);
                }
                return Then::Done;
            }
            _ => {}
        }
        if self.indent > seq_indent
            && let Some(bv) = self.start_block_value(Some(seq))
        {
            return Then::Push(bv);
        }
        Then::PopStep
    }

    fn flow_collection(&mut self, fc: &mut Token) -> Then {
        let st = self.st();
        if self.ty == Ty::FlowErrorEnd {
            return Then::PopFlows;
        }
        let Token::Flow {
            items,
            end,
            indent: fc_indent,
            ..
        } = fc
        else {
            unreachable!() // INFALLIBLE: the caller passes a flow collection token
        };
        let fc_indent = *fc_indent;
        if end.is_empty() {
            let open = |items: &mut Vec<Item>| -> bool {
                items.last().is_some_and(|it| it.value.is_none())
            };
            match self.ty {
                Ty::Comma | Ty::ExplicitKeyInd => {
                    match items.last_mut() {
                        Some(it) if it.sep.is_none() => it.start.push(st),
                        _ => items.push(Item::start(vec![st])),
                    }
                    return Then::Done;
                }
                Ty::MapValueInd => {
                    if !open(items) {
                        items.push(Item {
                            key: None,
                            sep: Some(vec![st]),
                            ..Item::default()
                        });
                    } else {
                        let it = items.last_mut().unwrap(); // INFALLIBLE: open(items) holds only with a last item
                        match &mut it.sep {
                            Some(sep) => sep.push(st),
                            None => {
                                it.key = None;
                                it.sep = Some(vec![st]);
                            }
                        }
                    }
                    return Then::Done;
                }
                Ty::Space | Ty::Comment | Ty::Newline | Ty::Anchor | Ty::Tag => {
                    if !open(items) {
                        items.push(Item::start(vec![st]));
                    } else {
                        let it = items.last_mut().unwrap(); // INFALLIBLE: open(items) holds only with a last item
                        match &mut it.sep {
                            Some(sep) => sep.push(st),
                            None => it.start.push(st),
                        }
                    }
                    return Then::Done;
                }
                Ty::Alias | Ty::Scalar | Ty::SingleQuotedScalar | Ty::DoubleQuotedScalar => {
                    let fs = self.flow_scalar();
                    let Token::Flow { items, .. } = fc else {
                        unreachable!() // INFALLIBLE: the caller passes a flow collection token
                    };
                    if !open(items) {
                        items.push(Item {
                            key: Some(Box::new(fs)),
                            sep: Some(Vec::new()),
                            ..Item::default()
                        });
                    } else {
                        let it = items.last_mut().unwrap(); // INFALLIBLE: open(items) holds only with a last item
                        if it.sep.is_some() {
                            return Then::Push(fs);
                        }
                        it.key = Some(Box::new(fs));
                        it.sep = Some(Vec::new());
                    }
                    return Then::Done;
                }
                Ty::FlowMapEnd | Ty::FlowSeqEnd => {
                    end.push(st);
                    return Then::Done;
                }
                _ => {}
            }
            return match self.start_block_value(Some(fc)) {
                Some(bv) => Then::Push(bv),
                None => Then::PopStep,
            };
        }
        let parent = self.stack.last();
        let parent_is_flow = matches!(parent, Some(Token::Flow { .. }));
        if let Some(Token::BlockMap {
            indent,
            items: pitems,
            ..
        }) = parent
            && ((self.ty == Ty::MapValueInd && *indent == fc_indent)
                || (self.ty == Ty::Newline && pitems.last().is_some_and(|it| it.sep.is_none())))
        {
            return Then::PopStep;
        }
        if self.ty == Ty::MapValueInd && !parent_is_flow && parent.is_some() {
            let start = get_first_key_start_props(get_prev_props(self.stack.last_mut()));
            fix_flow_seq_items(fc);
            let Token::Flow { end, .. } = fc else {
                unreachable!() // INFALLIBLE: the caller passes a flow collection token
            };
            let mut sep = end.split_off(1.min(end.len()));
            sep.push(st);
            return Then::Wrap(start, sep);
        }
        self.line_end(fc)
    }

    fn flow_scalar(&mut self) -> Token {
        self.add_new_lines();
        Token::FlowScalar {
            ty: self.ty,
            offset: self.offset,
            indent: self.indent,
            src: self.src,
            end: None,
        }
    }

    fn start_block_value(&mut self, parent: Option<&mut Token>) -> Option<Token> {
        let st = self.st();
        Some(match self.ty {
            Ty::Alias | Ty::Scalar | Ty::SingleQuotedScalar | Ty::DoubleQuotedScalar => {
                self.flow_scalar()
            }
            Ty::BlockScalarHeader => Token::BlockScalar {
                offset: self.offset,
                indent: self.indent,
                props: vec![Token::Src(st)],
                src: (0, 0),
            },
            Ty::FlowMapStart | Ty::FlowSeqStart => Token::Flow {
                offset: self.offset,
                indent: self.indent,
                start: st,
                items: Vec::new(),
                end: Vec::new(),
            },
            Ty::SeqItemInd => Token::BlockSeq {
                offset: self.offset,
                indent: self.indent,
                items: vec![Item::start(vec![st])],
            },
            Ty::ExplicitKeyInd => {
                self.on_key_line = true;
                let mut start = get_first_key_start_props(get_prev_props(parent));
                start.push(st);
                Token::BlockMap {
                    offset: self.offset,
                    indent: self.indent,
                    items: vec![Item {
                        start,
                        explicit_key: true,
                        ..Item::default()
                    }],
                }
            }
            Ty::MapValueInd => {
                self.on_key_line = true;
                let start = get_first_key_start_props(get_prev_props(parent));
                Token::BlockMap {
                    offset: self.offset,
                    indent: self.indent,
                    items: vec![Item {
                        start,
                        key: None,
                        sep: Some(vec![st]),
                        ..Item::default()
                    }],
                }
            }
            _ => return None,
        })
    }

    fn document_end(&mut self, doc_end: &mut Token) -> Then {
        if self.ty != Ty::DocMode {
            let Token::DocEnd { end, .. } = doc_end else {
                unreachable!() // INFALLIBLE: the caller passes a document end token
            };
            end.get_or_insert_with(Vec::new).push(self.st());
            if self.ty == Ty::Newline {
                return Then::Pop(None);
            }
        }
        Then::Done
    }

    fn line_end(&mut self, token: &mut Token) -> Then {
        match self.ty {
            Ty::Comma
            | Ty::DocStart
            | Ty::DocEnd
            | Ty::FlowSeqEnd
            | Ty::FlowMapEnd
            | Ty::MapValueInd => Then::PopStep,
            ty => {
                if ty == Ty::Newline {
                    self.on_key_line = false;
                }
                let st = self.st();
                match token {
                    Token::FlowScalar { end, .. } | Token::Document { end, .. } => {
                        end.get_or_insert_with(Vec::new).push(st)
                    }
                    Token::Flow { end, .. } => end.push(st),
                    _ => {}
                }
                if ty == Ty::Newline {
                    Then::Pop(None)
                } else {
                    Then::Done
                }
            }
        }
    }
}

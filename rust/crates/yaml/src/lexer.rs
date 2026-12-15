//! parse/lexer.ts: splits the input into lexemes, always lexing the whole input at once
//! (`atEnd`), so the states that wait for more input never run.

#![forbid(unsafe_code)]

use crate::cst::{BOM, DOCUMENT, FLOW_END, SCALAR};

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Stream,
    BlockStart,
    Doc,
    Flow,
}

const fn c(ch: char) -> u16 {
    ch as u16
}

fn is_empty(ch: Option<u16>) -> bool {
    ch.is_none()
        || matches!(ch, Some(x) if x == c(' ') || x == c('\n') || x == c('\r') || x == c('\t'))
}

fn is_flow_indicator(ch: Option<u16>) -> bool {
    matches!(ch, Some(x) if x == c(',') || x == c('[') || x == c(']') || x == c('{') || x == c('}'))
}

fn is_not_anchor_char(ch: Option<u16>) -> bool {
    is_empty(ch) || is_flow_indicator(ch)
}

fn is_hex(ch: Option<u16>) -> bool {
    matches!(ch, Some(x) if x < 128 && (x as u8).is_ascii_hexdigit())
}

fn is_tag_char(x: u16) -> bool {
    x < 128 && {
        let b = x as u8;
        b.is_ascii_alphanumeric() || b"-#;/?:@&=+$_.!~*'()".contains(&b)
    }
}

/// The buffer: the input, then the three control characters, so a lexeme is always a range.
pub fn buffer(text: &str) -> Vec<u16> {
    let mut b: Vec<u16> = text.encode_utf16().collect();
    b.extend([DOCUMENT, FLOW_END, SCALAR]);
    b
}

pub struct Lexer<'a> {
    b: &'a [u16],
    n: usize,
    pos: usize,
    block_scalar_indent: i64,
    block_scalar_keep: bool,
    flow_key: bool,
    flow_level: i64,
    indent_next: i64,
    indent_value: i64,
    pub out: Vec<(usize, usize)>,
}

impl<'a> Lexer<'a> {
    /// Lexes `b` (from `buffer`), whose input is `n` code units long.
    pub fn lex(b: &'a [u16], n: usize) -> Vec<(usize, usize)> {
        let mut lx = Lexer {
            b,
            n,
            pos: 0,
            block_scalar_indent: -1,
            block_scalar_keep: false,
            flow_key: false,
            flow_level: 0,
            indent_next: 0,
            indent_value: 0,
            out: Vec::new(),
        };
        let mut next = State::Stream;
        while lx.pos < lx.n {
            next = lx.parse_next(next);
        }
        lx.out
    }

    fn ch(&self, i: isize) -> Option<u16> {
        if i < 0 || i as usize >= self.n {
            None
        } else {
            Some(self.b[i as usize])
        }
    }

    fn char_at(&self, k: isize) -> Option<u16> {
        self.ch(self.pos as isize + k)
    }

    fn index_of(&self, ch: u16, from: usize) -> isize {
        if from >= self.n {
            return -1;
        }
        self.b[from..self.n]
            .iter()
            .position(|&x| x == ch)
            .map_or(-1, |p| (from + p) as isize)
    }

    fn emit(&mut self, s: usize, e: usize) {
        self.out.push((s, e));
    }

    fn control(&mut self, ch: u16) {
        let at = match ch {
            DOCUMENT => self.n,
            FLOW_END => self.n + 1,
            _ => self.n + 2,
        };
        self.emit(at, at + 1);
    }

    fn at_line_end(&self) -> bool {
        let mut i = self.pos as isize;
        let mut ch = self.ch(i);
        while ch == Some(c(' ')) || ch == Some(c('\t')) {
            i += 1;
            ch = self.ch(i);
        }
        match ch {
            None => true,
            Some(x) if x == c('#') || x == c('\n') => true,
            Some(x) if x == c('\r') => self.ch(i + 1) == Some(c('\n')),
            _ => false,
        }
    }

    fn continue_scalar(&self, offset: isize) -> isize {
        let mut ch = self.ch(offset);
        if self.indent_next > 0 {
            let mut indent: isize = 0;
            while ch == Some(c(' ')) {
                indent += 1;
                ch = self.ch(indent + offset);
            }
            if ch == Some(c('\r')) {
                let next = self.ch(indent + offset + 1);
                if next == Some(c('\n')) {
                    return offset + indent + 1;
                }
            }
            return if ch == Some(c('\n')) || indent as i64 >= self.indent_next {
                offset + indent
            } else {
                -1
            };
        }
        if ch == Some(c('-')) || ch == Some(c('.')) {
            let dt = self.substr(offset.max(0) as usize, 3);
            if (dt == [c('-'); 3] || dt == [c('.'); 3]) && is_empty(self.ch(offset + 3)) {
                return -1;
            }
        }
        offset
    }

    fn substr(&self, from: usize, len: usize) -> &[u16] {
        let s = from.min(self.n);
        &self.b[s..(from + len).min(self.n)]
    }

    /// `getLine()` as a range of the buffer (JS substring swaps a start past its end).
    fn get_line(&self) -> (usize, usize) {
        let end = self.index_of(c('\n'), self.pos);
        let mut end = if end == -1 { self.n as isize } else { end };
        if (end as usize) < self.n && self.ch(end - 1) == Some(c('\r')) {
            end -= 1;
        }
        let (a, b) = (self.pos as isize, end);
        let (a, b) = if a <= b { (a, b) } else { (b, a) };
        (a as usize, (b as usize).min(self.n))
    }

    fn parse_next(&mut self, next: State) -> State {
        match next {
            State::Stream => self.parse_stream(),
            State::BlockStart => self.parse_block_start(),
            State::Doc => self.parse_document(),
            State::Flow => self.parse_flow_collection(),
        }
    }

    fn parse_stream(&mut self) -> State {
        let (mut ls, le) = self.get_line();
        if ls < le && self.b[ls] == BOM {
            self.push_count(1);
            ls += 1;
        }
        let line = &self.b[ls.min(le)..le];
        if line.first() == Some(&c('%')) {
            let line = line.to_vec();
            let at = |i: isize| -> Option<u16> {
                if i < 0 {
                    None
                } else {
                    line.get(i as usize).copied()
                }
            };
            let mut dir_end = line.len() as isize;
            let find = |from: usize| {
                line[from.min(line.len())..]
                    .iter()
                    .position(|&x| x == c('#'))
                    .map(|p| (p + from) as isize)
                    .unwrap_or(-1)
            };
            let mut cs = find(0);
            while cs != -1 {
                let ch = at(cs - 1);
                if ch == Some(c(' ')) || ch == Some(c('\t')) {
                    dir_end = cs - 1;
                    break;
                }
                cs = find(cs as usize + 1);
            }
            loop {
                let ch = at(dir_end - 1);
                if ch == Some(c(' ')) || ch == Some(c('\t')) {
                    dir_end -= 1;
                } else {
                    break;
                }
            }
            let n = self.push_count(dir_end.max(0) as usize) + self.push_spaces(true);
            self.push_count(line.len().saturating_sub(n));
            // yaml calls pushNewline() here without running it: the newline is lexed next round.
            return State::Stream;
        }
        if self.at_line_end() {
            let sp = self.push_spaces(true);
            self.push_count(line.len().saturating_sub(sp));
            self.push_newline();
            return State::Stream;
        }
        self.control(DOCUMENT);
        self.parse_line_start()
    }

    fn parse_line_start(&mut self) -> State {
        let ch = self.char_at(0);
        if ch == Some(c('-')) || ch == Some(c('.')) {
            let s = self.substr(self.pos, 3);
            let dash = s == [c('-'); 3];
            if (dash || s == [c('.'); 3]) && is_empty(self.char_at(3)) {
                self.push_count(3);
                self.indent_value = 0;
                self.indent_next = 0;
                return if dash { State::Doc } else { State::Stream };
            }
        }
        self.indent_value = self.push_spaces(false) as i64;
        if self.indent_next > self.indent_value && !is_empty(self.char_at(1)) {
            self.indent_next = self.indent_value;
        }
        self.parse_block_start()
    }

    fn parse_block_start(&mut self) -> State {
        let ch0 = self.char_at(0);
        let ch1 = self.char_at(1);
        if (ch0 == Some(c('-')) || ch0 == Some(c('?')) || ch0 == Some(c(':'))) && is_empty(ch1) {
            let n = self.push_count(1) + self.push_spaces(true);
            self.indent_next = self.indent_value + 1;
            self.indent_value += n as i64;
            return State::BlockStart;
        }
        State::Doc
    }

    fn parse_document(&mut self) -> State {
        self.push_spaces(true);
        let (ls, le) = self.get_line();
        let line = self.b[ls..le].to_vec();
        let mut n = self.push_indicators();
        match line.get(n).copied() {
            Some(x) if x == c('#') => {
                self.push_count(line.len().saturating_sub(n));
                self.push_newline();
                self.parse_line_start()
            }
            None => {
                self.push_newline();
                self.parse_line_start()
            }
            Some(x) if x == c('{') || x == c('[') => {
                self.push_count(1);
                self.flow_key = false;
                self.flow_level = 1;
                State::Flow
            }
            Some(x) if x == c('}') || x == c(']') => {
                self.push_count(1);
                State::Doc
            }
            Some(x) if x == c('*') => {
                self.push_until(is_not_anchor_char);
                State::Doc
            }
            Some(x) if x == c('"') || x == c('\'') => self.parse_quoted_scalar(),
            Some(x) if x == c('|') || x == c('>') => {
                n += self.parse_block_scalar_header();
                n += self.push_spaces(true);
                self.push_count(line.len().saturating_sub(n));
                self.push_newline();
                self.parse_block_scalar()
            }
            _ => self.parse_plain_scalar(),
        }
    }

    fn parse_flow_collection(&mut self) -> State {
        let mut indent: i64 = -1;
        loop {
            let nl = self.push_newline();
            let mut sp;
            if nl > 0 {
                sp = self.push_spaces(false);
                indent = sp as i64;
                self.indent_value = indent;
            } else {
                sp = 0;
            }
            sp += self.push_spaces(true);
            if nl + sp == 0 {
                break;
            }
        }
        let (ls, le) = self.get_line();
        let line = self.b[ls..le].to_vec();
        let l0 = line.first().copied();
        let marker = |m: u16| line.len() >= 3 && line[..3] == [m; 3];
        if (indent != -1 && indent < self.indent_next && l0 != Some(c('#')))
            || (indent == 0 && (marker(c('-')) || marker(c('.'))) && is_empty(line.get(3).copied()))
        {
            let at_flow_end_marker = indent == self.indent_next - 1
                && self.flow_level == 1
                && (l0 == Some(c(']')) || l0 == Some(c('}')));
            if !at_flow_end_marker {
                self.flow_level = 0;
                self.control(FLOW_END);
                return self.parse_line_start();
            }
        }
        let mut n = 0;
        while line.get(n) == Some(&c(',')) {
            n += self.push_count(1);
            n += self.push_spaces(true);
            self.flow_key = false;
        }
        n += self.push_indicators();
        match line.get(n).copied() {
            None => State::Flow,
            Some(x) if x == c('#') => {
                self.push_count(line.len().saturating_sub(n));
                State::Flow
            }
            Some(x) if x == c('{') || x == c('[') => {
                self.push_count(1);
                self.flow_key = false;
                self.flow_level += 1;
                State::Flow
            }
            Some(x) if x == c('}') || x == c(']') => {
                self.push_count(1);
                self.flow_key = true;
                self.flow_level -= 1;
                if self.flow_level != 0 {
                    State::Flow
                } else {
                    State::Doc
                }
            }
            Some(x) if x == c('*') => {
                self.push_until(is_not_anchor_char);
                State::Flow
            }
            Some(x) if x == c('"') || x == c('\'') => {
                self.flow_key = true;
                self.parse_quoted_scalar()
            }
            Some(x) => {
                if x == c(':') {
                    let next = self.char_at(1);
                    if self.flow_key || is_empty(next) || next == Some(c(',')) {
                        self.flow_key = false;
                        self.push_count(1);
                        self.push_spaces(true);
                        return State::Flow;
                    }
                }
                self.flow_key = false;
                self.parse_plain_scalar()
            }
        }
    }

    fn parse_quoted_scalar(&mut self) -> State {
        let quote = self.char_at(0).unwrap_or(0);
        let mut end = self.index_of(quote, self.pos + 1);
        if quote == c('\'') {
            while end != -1 && self.ch(end + 1) == Some(c('\'')) {
                end = self.index_of(c('\''), end as usize + 2);
            }
        } else {
            while end != -1 {
                let mut k = 0;
                while self.ch(end - 1 - k) == Some(c('\\')) {
                    k += 1;
                }
                if k % 2 == 0 {
                    break;
                }
                end = self.index_of(c('"'), end as usize + 1);
            }
        }
        // Only looking for newlines within the quotes (`substring(0, -1)` is empty).
        let qb_end = end.max(0) as usize;
        let qb_index = |from: isize| -> isize {
            let from = from.max(0) as usize;
            if from >= qb_end {
                return -1;
            }
            self.b[from..qb_end]
                .iter()
                .position(|&x| x == c('\n'))
                .map_or(-1, |p| (from + p) as isize)
        };
        let mut nl = qb_index(self.pos as isize);
        if nl != -1 {
            while nl != -1 {
                let cs = self.continue_scalar(nl + 1);
                if cs == -1 {
                    break;
                }
                nl = qb_index(cs);
            }
            if nl != -1 {
                end = nl
                    - if self.ch(nl - 1) == Some(c('\r')) {
                        2
                    } else {
                        1
                    };
            }
        }
        if end == -1 {
            end = self.n as isize;
        }
        self.push_to_index((end + 1) as usize, false);
        if self.flow_level != 0 {
            State::Flow
        } else {
            State::Doc
        }
    }

    fn parse_block_scalar_header(&mut self) -> usize {
        self.block_scalar_indent = -1;
        self.block_scalar_keep = false;
        let mut i = self.pos as isize;
        loop {
            i += 1;
            let ch = self.ch(i);
            if ch == Some(c('+')) {
                self.block_scalar_keep = true;
            } else if let Some(x) = ch.filter(|&x| x > c('0') && x <= c('9')) {
                self.block_scalar_indent = i64::from(x - c('0')) - 1;
            } else if ch != Some(c('-')) {
                break;
            }
        }
        self.push_until(|ch| is_empty(ch) || ch == Some(c('#')))
    }

    fn parse_block_scalar(&mut self) -> State {
        let mut nl: isize = self.pos as isize - 1;
        let mut indent: i64 = 0;
        let mut ch;
        let mut i = self.pos as isize;
        loop {
            ch = self.ch(i);
            let Some(x) = ch else { break };
            if x == c(' ') {
                indent += 1;
            } else if x == c('\n') {
                nl = i;
                indent = 0;
            } else if x == c('\r') && self.ch(i + 1) == Some(c('\n')) {
                // the \n follows
            } else {
                break;
            }
            i += 1;
        }
        if indent >= self.indent_next {
            if self.block_scalar_indent == -1 {
                self.indent_next = indent;
            } else {
                self.indent_next = self.block_scalar_indent
                    + if self.indent_next == 0 {
                        1
                    } else {
                        self.indent_next
                    };
            }
            loop {
                let cs = self.continue_scalar(nl + 1);
                if cs == -1 {
                    break;
                }
                nl = self.index_of(c('\n'), cs as usize);
                if nl == -1 {
                    break;
                }
            }
            if nl == -1 {
                nl = self.n as isize;
            }
        }
        // Trailing insufficiently indented tabs are invalid.
        // To catch that during parsing, we include them in the block scalar value.
        let mut i = nl + 1;
        let mut ch = self.ch(i);
        while ch == Some(c(' ')) {
            i += 1;
            ch = self.ch(i);
        }
        if ch == Some(c('\t')) {
            while matches!(ch, Some(x) if x == c('\t') || x == c(' ') || x == c('\r') || x == c('\n'))
            {
                i += 1;
                ch = self.ch(i);
            }
            nl = i - 1;
        } else if !self.block_scalar_keep {
            loop {
                let mut i = nl - 1;
                let mut ch = self.ch(i);
                if ch == Some(c('\r')) {
                    i -= 1;
                    ch = self.ch(i);
                }
                let last_char = i; // Drop the line if last char not more indented
                while ch == Some(c(' ')) {
                    i -= 1;
                    ch = self.ch(i);
                }
                if ch == Some(c('\n'))
                    && i >= self.pos as isize
                    && i + 1 + indent as isize > last_char
                {
                    nl = i;
                } else {
                    break;
                }
            }
        }
        self.control(SCALAR);
        self.push_to_index((nl + 1).max(0) as usize, true);
        self.parse_line_start()
    }

    fn parse_plain_scalar(&mut self) -> State {
        let in_flow = self.flow_level > 0;
        let mut end: isize = self.pos as isize - 1;
        let mut i: isize = self.pos as isize - 1;
        loop {
            i += 1;
            let Some(mut ch) = self.ch(i) else { break };
            if ch == c(':') {
                let next = self.ch(i + 1);
                if is_empty(next) || (in_flow && is_flow_indicator(next)) {
                    break;
                }
                end = i;
            } else if is_empty(Some(ch)) {
                let mut next = self.ch(i + 1);
                if ch == c('\r') {
                    if next == Some(c('\n')) {
                        i += 1;
                        ch = c('\n');
                        next = self.ch(i + 1);
                    } else {
                        end = i;
                    }
                }
                if next == Some(c('#')) || (in_flow && is_flow_indicator(next)) {
                    break;
                }
                if ch == c('\n') {
                    let cs = self.continue_scalar(i + 1);
                    if cs == -1 {
                        break;
                    }
                    i = i.max(cs - 2); // to advance, but still account for ' #'
                }
            } else {
                if in_flow && is_flow_indicator(Some(ch)) {
                    break;
                }
                end = i;
            }
        }
        self.control(SCALAR);
        self.push_to_index((end + 1).max(0) as usize, true);
        if in_flow { State::Flow } else { State::Doc }
    }

    fn push_count(&mut self, n: usize) -> usize {
        if n > 0 {
            let s = self.pos.min(self.n);
            let e = (self.pos + n).min(self.n);
            self.emit(s, e);
            self.pos += n;
            return n;
        }
        0
    }

    fn push_to_index(&mut self, i: usize, allow_empty: bool) -> usize {
        let e = i.min(self.n);
        if e > self.pos {
            let len = e - self.pos;
            self.emit(self.pos, e);
            self.pos += len;
            len
        } else {
            if allow_empty {
                self.emit(self.pos.min(self.n), self.pos.min(self.n));
            }
            0
        }
    }

    fn push_indicators(&mut self) -> usize {
        let mut n = 0;
        loop {
            match self.char_at(0) {
                Some(x) if x == c('!') => {
                    n += self.push_tag();
                    n += self.push_spaces(true);
                }
                Some(x) if x == c('&') => {
                    n += self.push_until(is_not_anchor_char);
                    n += self.push_spaces(true);
                }
                Some(x) if x == c('-') || x == c('?') || x == c(':') => {
                    let in_flow = self.flow_level > 0;
                    let ch1 = self.char_at(1);
                    if is_empty(ch1) || (in_flow && is_flow_indicator(ch1)) {
                        if !in_flow {
                            self.indent_next = self.indent_value + 1;
                        } else if self.flow_key {
                            self.flow_key = false;
                        }
                        n += self.push_count(1);
                        n += self.push_spaces(true);
                    } else {
                        break;
                    }
                }
                _ => break,
            }
        }
        n
    }

    fn push_tag(&mut self) -> usize {
        if self.char_at(1) == Some(c('<')) {
            let mut i = self.pos as isize + 2;
            let mut ch = self.ch(i);
            while !is_empty(ch) && ch != Some(c('>')) {
                i += 1;
                ch = self.ch(i);
            }
            let to = if ch == Some(c('>')) { i + 1 } else { i };
            self.push_to_index(to as usize, false)
        } else {
            let mut i = self.pos as isize + 1;
            let mut ch = self.ch(i);
            while let Some(x) = ch {
                if is_tag_char(x) {
                    i += 1;
                    ch = self.ch(i);
                } else if x == c('%') && is_hex(self.ch(i + 1)) && is_hex(self.ch(i + 2)) {
                    i += 3;
                    ch = self.ch(i);
                } else {
                    break;
                }
            }
            self.push_to_index(i as usize, false)
        }
    }

    fn push_newline(&mut self) -> usize {
        let ch = self.ch(self.pos as isize);
        if ch == Some(c('\n')) {
            self.push_count(1)
        } else if ch == Some(c('\r')) && self.char_at(1) == Some(c('\n')) {
            self.push_count(2)
        } else {
            0
        }
    }

    fn push_spaces(&mut self, allow_tabs: bool) -> usize {
        let mut i = self.pos;
        while i < self.n && (self.b[i] == c(' ') || (allow_tabs && self.b[i] == c('\t'))) {
            i += 1;
        }
        let n = i - self.pos.min(i);
        if n > 0 {
            self.emit(self.pos, i);
            self.pos = i;
        }
        n
    }

    fn push_until(&mut self, test: impl Fn(Option<u16>) -> bool) -> usize {
        let mut i = self.pos as isize;
        let mut ch = self.ch(i);
        while !test(ch) {
            i += 1;
            ch = self.ch(i);
        }
        self.push_to_index(i as usize, false)
    }
}

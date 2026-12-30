//! The statements, blocks and brackets of a source file, from its tokens alone.
use super::lex::{Kind, Language, Token, lex};
use std::ops::Range;
use std::time::Instant;

pub(super) struct Source<'a> {
    deadline: Instant,
    pub language: Language,
    pub tokens: Vec<Token<'a>>,
    /// The statement each token is part of. A block in a statement holds statements of its own.
    pub statement: Vec<usize>,
    pub statements: Vec<Statement>,
    pub blocks: Vec<Block>,
    /// Where each opening bracket closes.
    close: Vec<usize>,
    /// The bracket around each token.
    parent: Vec<Option<usize>>,
}

pub(super) struct Statement {
    pub head: usize,
    last: usize,
    pub block: usize,
}

pub(super) struct Block {
    pub tokens: Range<usize>,
    /// The statement that opened it.
    pub owner: Option<usize>,
}

struct Frame {
    /// The bracket that opened it.
    open: Option<usize>,
    /// Unset for brackets that hold no statements.
    block: Option<usize>,
    statement: Option<usize>,
    column: usize,
}

impl<'a> Source<'a> {
    pub fn expired(&self) -> bool {
        Instant::now() >= self.deadline
    }

    pub fn read(file: &str, text: &'a str, deadline: Instant) -> Option<Self> {
        let language = Language::of(file);
        let tokens = lex(text, language);
        let end = tokens.len();
        let mut source = Self {
            deadline,
            language,
            statement: Vec::with_capacity(end),
            statements: Vec::new(),
            blocks: vec![Block {
                tokens: 0..end,
                owner: None,
            }],
            close: vec![end; end],
            parent: Vec::with_capacity(end),
            tokens,
        };
        let mut stack = vec![Frame {
            open: None,
            block: Some(0),
            statement: None,
            column: 0,
        }];
        for at in 0..end {
            if source.expired() {
                return None;
            }
            source.place(at, &mut stack);
        }
        Some(source)
    }

    fn place(&mut self, at: usize, stack: &mut Vec<Frame>) {
        let token = &self.tokens[at];
        let mark = if token.kind == Kind::Mark {
            token.text
        } else {
            ""
        };
        if matches!(mark, ")" | "]" | "}") {
            // Blocks set by indentation have no bracket to close.
            if let Some(found) = stack.iter().rposition(|frame| frame.open.is_some()) {
                for frame in stack.drain(found..) {
                    if let Some(open) = frame.open {
                        self.close[open] = at;
                    }
                    if let Some(block) = frame.block {
                        self.blocks[block].tokens.end = at;
                    }
                }
            }
        } else {
            self.begin(at, stack);
        }
        let Some(top) = stack.last_mut() else { return };
        let statement = *top.statement.get_or_insert_with(|| {
            self.statements.push(Statement {
                head: at,
                last: at,
                block: top.block.unwrap_or_default(),
            });
            self.statements.len() - 1
        });
        self.statement.push(statement);
        self.statements[statement].last = at;
        self.parent.push(top.open);
        if matches!(mark, "(" | "[" | "{") {
            let block = (mark == "{" && self.opens_block(at)).then(|| {
                self.blocks.push(Block {
                    tokens: at + 1..self.tokens.len(),
                    owner: Some(statement),
                });
                self.blocks.len() - 1
            });
            stack.push(Frame {
                open: Some(at),
                block,
                statement: if block.is_some() {
                    None
                } else {
                    Some(statement)
                },
                column: 0,
            });
        } else if mark == ";" && top.block.is_some() && !self.header(statement) {
            top.statement = None;
        }
    }

    /// Starts a statement at `at` when the one before it ended.
    fn begin(&mut self, at: usize, stack: &mut Vec<Frame>) {
        let token = &self.tokens[at];
        let Some(top) = stack.last_mut() else { return };
        let Some(last) = at.checked_sub(1).map(|last| &self.tokens[last]) else {
            return;
        };
        if top.block.is_none() {
            return;
        }
        if token.first && !self.continues(last, token) {
            top.statement = None;
            if self.language.indented() {
                self.indent(at, stack);
            }
        } else if last.is("}") && token.kind == Kind::Word && self.closed_block(at - 1) {
            top.statement = None;
        }
    }

    fn indent(&mut self, at: usize, stack: &mut Vec<Frame>) {
        let column = self.tokens[at].column;
        while let Some(top) = stack.last()
            && top.open.is_none()
            && top.column > column
            && stack.len() > 1
        {
            if let Some(block) = top.block {
                self.blocks[block].tokens.end = at;
            }
            stack.pop();
        }
        let Some(top) = stack.last_mut() else { return };
        top.statement = None;
        if column > top.column {
            self.blocks.push(Block {
                tokens: at..self.tokens.len(),
                owner: Some(self.statement[at - 1]),
            });
            stack.push(Frame {
                open: None,
                block: Some(self.blocks.len() - 1),
                statement: None,
                column,
            });
        }
    }

    fn closed_block(&self, close: usize) -> bool {
        self.blocks.iter().rev().any(|b| b.tokens.end == close)
    }

    fn continues(&self, last: &Token, next: &Token) -> bool {
        const JOINS: [&str; 7] = [".", "&&", "||", "+", ",", "=", "\\"];
        let mark =
            |token: &Token, marks: &[&str]| token.kind == Kind::Mark && marks.contains(&token.text);
        if self.language.indented() {
            return mark(last, &JOINS) || next.is(".");
        }
        mark(last, &JOINS)
            || mark(
                last,
                &[
                    ":=", "=>", "->", "?", ":", "|", "&", "==", "===", "!=", "!==", "!",
                ],
            )
            || ["await", "new"].iter().any(|word| last.word(word))
            || mark(
                next,
                &[
                    ".", "&&", "||", "+", ",", "=", "?", ":", "|", "=>", "{", "==", "!=",
                ],
            )
    }

    /// Go's `if value := call(); value != 1 {` is one statement.
    fn header(&self, statement: usize) -> bool {
        self.language == Language::Go
            && ["if", "for", "switch"]
                .iter()
                .any(|word| self.tokens[self.statements[statement].head].word(word))
    }

    fn opens_block(&self, at: usize) -> bool {
        if self.language.indented() {
            return false;
        }
        let Some(last) = at.checked_sub(1).map(|last| &self.tokens[last]) else {
            return true;
        };
        if last.kind == Kind::Mark && matches!(last.text, ")" | "=>" | "->" | ";" | "{" | "}") {
            return true;
        }
        if self.language != Language::Script {
            return last.kind == Kind::Word && last.text != "return" || last.is(">");
        }
        ["else", "try", "do", "finally"]
            .iter()
            .any(|w| last.word(w))
            || (last.kind != Kind::Text
                && !matches!(last.text, "(" | "," | "=" | ":" | "[" | "?")
                && self
                    .own(self.statement[at])
                    .any(|i| self.tokens[i].word("class") || self.tokens[i].word("function")))
    }

    /// The statement's own tokens, without those of the blocks inside it.
    pub fn own(&self, statement: usize) -> impl Iterator<Item = usize> + '_ {
        let Statement { head, last, .. } = self.statements[statement];
        (head..=last).filter(move |at| self.statement.get(*at) == Some(&statement))
    }

    pub fn is(&self, at: usize, mark: &str) -> bool {
        self.tokens.get(at).is_some_and(|token| token.is(mark))
    }

    pub fn word(&self, at: usize) -> Option<&'a str> {
        let token = self.tokens.get(at)?;
        (token.kind == Kind::Word).then_some(token.text)
    }

    /// The word right before `at`.
    pub fn before(&self, at: usize) -> Option<&'a str> {
        self.word(at.checked_sub(1)?)
    }

    pub fn follows(&self, at: usize, marks: &[&str]) -> bool {
        at > 0 && marks.iter().any(|mark| self.is(at - 1, mark))
    }

    pub fn close(&self, open: usize) -> usize {
        self.close[open]
    }

    pub fn parent(&self, at: usize) -> Option<usize> {
        self.parent.get(at).copied().flatten()
    }

    /// The arguments between the bracket at `open` and its end.
    pub fn arguments(&self, open: usize) -> Vec<Range<usize>> {
        let mut out = Vec::new();
        let mut from = open + 1;
        let end = self.close[open];
        let commas =
            (open + 1..end).filter(|&at| self.is(at, ",") && self.parent[at] == Some(open));
        for at in commas.chain([end]) {
            if at > from {
                out.push(from..at);
            }
            from = at + 1;
        }
        out
    }

    /// Whether these tokens hold a function.
    pub fn function(&self, mut tokens: Range<usize>) -> bool {
        tokens.any(|at| self.is(at, "=>") || self.word(at) == Some("function"))
    }
}

/// As names are compared: `status_code`, `statusCode` and `StatusCode` are one.
pub(super) fn plain(word: &str) -> String {
    word.replace('_', "").to_ascii_lowercase()
}

//! The parts of a test file that do not run, or are expected to fail.
use super::lex::{Kind, Language};
use super::outline::{Source, plain};
use std::ops::Range;

pub(super) fn regions(source: &Source) -> Vec<Range<usize>> {
    let mut out: Vec<_> = (0..source.statements.len())
        .take_while(|_| !source.expired())
        .filter_map(|statement| stopped(source, statement).or_else(|| marked(source, statement)))
        .collect();
    for at in 0..source.tokens.len() {
        if source.expired() {
            break;
        }
        out.extend(match source.language {
            Language::Script => titled(source, at),
            Language::Python | Language::Ruby => None,
            _ => annotated(source, at),
        });
    }
    out
}

fn inactive(word: &str) -> bool {
    matches!(
        plain(word).as_str(),
        "skip" | "todo" | "fixme" | "failing" | "fails" | "xfail" | "expectedfailure"
    )
}

/// `it.skip('name', ...)`, `xdescribe('name', ...)` and `test('name', { skip: true }, ...)`.
fn titled(source: &Source, at: usize) -> Option<Range<usize>> {
    let word = source.word(at).filter(|_| !source.follows(at, &["."]))?;
    let mut off = matches!(
        word,
        "xit" | "xtest" | "xdescribe" | "xcontext" | "xspecify"
    );
    if !off
        && !matches!(
            word,
            "it" | "test" | "describe" | "context" | "specify" | "suite"
        )
    {
        return None;
    }
    let mut last = at;
    while source.is(last + 1, ".")
        && let Some(name) = source.word(last + 2)
    {
        off |= inactive(name);
        last += 2;
    }
    if source.tokens.get(last + 1)?.kind == Kind::Text {
        // The table of `each`.
        last += 1;
    }
    let mut open = last + 1;
    if !source.is(open, "(") {
        return None;
    }
    while source.is(source.close(open) + 1, "(") {
        open = source.close(open) + 1;
    }
    let end = source.close(open);
    let option = (open + 1..end)
        .take_while(|&i| !source.function(i..i + 1))
        .any(|i| {
            source.word(i).is_some_and(inactive)
                && source.is(i + 1, ":")
                && source.word(i + 2) != Some("false")
        });
    // Without a function it is a note inside a test, which `stopped` reads.
    let named = source.function(open..end) || source.arguments(open).len() > 1;
    ((off && named) || option).then_some(at..end)
}

/// `t.Skip()`, `this.skip()` and `pytest.skip()` stop the block they stand in, not an `if` around it.
fn stopped(source: &Source, statement: usize) -> Option<Range<usize>> {
    let head = source.statements[statement].head;
    let block = || {
        source.blocks[source.statements[statement].block]
            .tokens
            .clone()
    };
    let word = source.word(head)?;
    if source.language == Language::Ruby {
        let opens = source
            .own(statement)
            .any(|at| source.word(at) == Some("do"));
        return (matches!(word, "skip" | "pending") && !opens).then(block);
    }
    if word == "pytestmark" {
        return source
            .own(statement)
            .any(|at| source.word(at).is_some_and(inactive))
            .then(block);
    }
    let runner = matches!(
        word,
        "t" | "b" | "tb" | "this" | "$this" | "self" | "ctx" | "context" | "test" | "it" | "pytest"
    );
    let call = source.word(head + 2).filter(|_| source.is(head + 1, "."))?;
    let skips = inactive(call)
        || matches!(
            plain(call).as_str(),
            "skipf" | "skipnow" | "skiptest" | "marktestskipped"
        );
    if !runner || !skips || !source.is(head + 3, "(") {
        return None;
    }
    let arguments = source.arguments(head + 3);
    if source.function(head + 3..source.close(head + 3)) {
        return Some(head..source.close(head + 3));
    }
    // Playwright's `test.skip(condition)` skips only at times, and `it.skip(name, run)` is a test.
    let always = !matches!(word, "test" | "it")
        || arguments
            .first()
            .is_none_or(|first| source.word(first.start) == Some("true"));
    always.then(block)
}

/// A decorator, tag or `xit` that switches off the test it stands on.
fn marked(source: &Source, statement: usize) -> Option<Range<usize>> {
    let head = source.statements[statement].head;
    let block = source.statements[statement].block;
    let decorated = |statement: &usize| source.is(source.statements[*statement].head, "@");
    let off = match source.language {
        Language::Python | Language::Ruby if decorated(&statement) => source
            .own(statement)
            .take_while(|&at| !source.is(at, "("))
            .any(|at| source.word(at).is_some_and(inactive)),
        Language::Ruby => {
            matches!(
                source.word(head),
                Some(
                    "xit" | "xdescribe" | "xcontext" | "xspecify" | "xexample" | "skip" | "pending"
                )
            ) || source.own(statement).any(|at| {
                source.word(at) == Some("skip")
                    && source.is(at + 1, ":")
                    && source.word(at + 2) != Some("false")
            })
        }
        _ => false,
    };
    if !off {
        return None;
    }
    let mut after = (statement..source.statements.len())
        .filter(|next| source.statements[*next].block == block)
        .skip_while(decorated)
        .skip(1);
    let end = after
        .next()
        .map_or(source.blocks[block].tokens.end, |next| {
            source.statements[next].head
        });
    Some(head..end)
}

/// `@Disabled`, `@Ignore`, `#[ignore]` and `[Fact(Skip = "...")]` switch off the next block.
fn annotated(source: &Source, at: usize) -> Option<Range<usize>> {
    let off = match source.word(at)? {
        "Disabled" | "Ignore" => source.follows(at, &["@", "["]),
        "ignore" => source.follows(at, &["["]) && at > 1 && source.is(at - 2, "#"),
        "Skip" => source.is(at + 1, "="),
        _ => false,
    };
    if !off {
        return None;
    }
    let next = source.blocks.iter().filter(|block| block.tokens.start > at);
    let block = next.min_by_key(|block| block.tokens.start)?;
    Some(at..block.tokens.end)
}

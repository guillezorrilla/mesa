//! Text of several lines on one.

use crate::shared::formats::schema::is_js_space;

/// `oneLine`: every run of whitespace holding a line break becomes one space, then a trim.
pub(crate) fn one_line(text: &str) -> String {
    let mut out = String::new();
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut String| {
        if run.contains(['\r', '\n']) {
            out.push(' ');
        } else {
            out.push_str(run);
        }
        run.clear();
    };
    for c in text.chars() {
        if is_js_space(c) {
            run.push(c);
        } else {
            flush(&mut run, &mut out);
            out.push(c);
        }
    }
    flush(&mut run, &mut out);
    crate::shared::formats::schema::js_trim(&out).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_line_folds_breaks_only() {
        assert_eq!(one_line("  a \n\t b\r\nc  d "), "a b c  d");
    }
}

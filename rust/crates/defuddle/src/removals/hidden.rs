//! removals/hidden.ts `removeHiddenElements`: elements hidden by an inline style or a hidden
//! utility class. linkedom has no computed style, so only those two are read.

use html_markdown::dom::Dom;

use crate::constants::sel;
use crate::defuddle::select_document;
use crate::utils::{has_responsive_show_class, re, test};

pub fn remove_hidden_elements(d: &mut Dom) {
    let mut remove = Vec::new();
    for el in select_document(d, sel!("*")) {
        if d.tag(el) == "math"
            || sel!("math, [data-mathml], .katex-mathml")
                .first(d, el)
                .is_some()
        {
            continue;
        }
        if let Some(style) = d.attr(el, "style")
            && test(
                re!(
                    r"(?:^|;\s*)(?:display\s*:\s*none|visibility\s*:\s*hidden|opacity\s*:\s*0)(?:\s*;|\s*$)",
                    "i"
                ),
                style,
            )
        {
            remove.push(el);
            continue;
        }
        let class = d.attr(el, "class").unwrap_or_default();
        if class.is_empty() || has_responsive_show_class(class) {
            continue;
        }
        let hidden = class.split(html_markdown::js::is_space).any(|token| {
            token == "hidden"
                || token == "invisible"
                || (!token.contains('[')
                    && (token.ends_with(":hidden") || token.ends_with(":invisible")))
        });
        if hidden {
            remove.push(el);
        }
    }
    for el in remove {
        d.remove(el);
    }
}

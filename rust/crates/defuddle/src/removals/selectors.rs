//! removals/selectors.ts `removeBySelector`: known clutter by exact selectors (nav, footer, ads)
//! and by partial class, id and test-attribute names.

use html_markdown::dom::Dom;

use crate::constants::{
    EXACT_SELECTORS_JOINED, FOOTNOTE_LIST_SELECTORS, HIDDEN_EXACT_SELECTOR,
    HIDDEN_EXACT_SKIP_SELECTOR, PARTIAL_SELECTORS_ANCHORED_REGEX, PARTIAL_SELECTORS_REGEX,
    TEST_ATTRIBUTES_SELECTOR, sel,
};
use crate::defuddle::select_document;
use crate::utils::{class_name, has_responsive_show_class, id, re, test};

pub fn remove_by_selector(
    d: &mut Dom,
    remove_exact: bool,
    remove_partial: bool,
    main: usize,
    skip_hidden_exact: bool,
) {
    let mut remove: Vec<usize> = Vec::new();
    if remove_exact {
        for el in select_document(d, sel!(EXACT_SELECTORS_JOINED)) {
            if d.parent(el).is_none() {
                continue;
            }
            if skip_hidden_exact {
                let hidden_ancestor = sel!(HIDDEN_EXACT_SKIP_SELECTOR).closest(d, el);
                let role = d.attr(el, "role").unwrap_or_default().to_lowercase();
                if sel!(HIDDEN_EXACT_SELECTOR).matches(d, el)
                    || (hidden_ancestor.is_some() && role == "dialog")
                {
                    continue;
                }
            }
            if sel!("pre, code").closest(d, el).is_some() {
                continue;
            }
            if sel!(HIDDEN_EXACT_SELECTOR).matches(d, el)
                && has_responsive_show_class(class_name(d, el))
            {
                continue;
            }
            remove.push(el);
        }
    }
    if remove_partial {
        let partial = re!(PARTIAL_SELECTORS_REGEX, "i");
        let anchored = re!(PARTIAL_SELECTORS_ANCHORED_REGEX, "i");
        let mut all = select_document(d, sel!(TEST_ATTRIBUTES_SELECTOR));
        for el in sel!(TEST_ATTRIBUTES_SELECTOR).all(d, main) {
            if !all.contains(&el) {
                all.push(el);
            }
        }
        for el in all {
            if remove.contains(&el) || sel!("[data-defuddle]").closest(d, el).is_some() {
                continue;
            }
            let tag = d.tag(el);
            if tag == "code"
                || tag == "pre"
                || sel!("pre").first(d, el).is_some()
                || sel!("code, pre").closest(d, el).is_some()
            {
                continue;
            }
            let heading = matches!(tag, "h1" | "h2" | "h3" | "h4" | "h5" | "h6");
            let attrs = if heading {
                class_name(d, el).to_lowercase()
            } else {
                let a = |n| d.attr(el, n).unwrap_or_default();
                format!(
                    "{} {} {} {} {} {} {}",
                    class_name(d, el),
                    a("data-component"),
                    a("data-test"),
                    a("data-testid"),
                    a("data-test-id"),
                    a("data-qa"),
                    a("data-cy")
                )
                .to_lowercase()
            };
            let idl = if heading {
                String::new()
            } else {
                id(d, el).to_lowercase()
            };
            let has_attrs = !html_markdown::js::trim(&attrs).is_empty();
            if !has_attrs && idl.is_empty() {
                continue;
            }
            let attrs_match = has_attrs && test(partial, &attrs);
            let id_match = !idl.is_empty()
                && if test(re!(r"[\s_\-:.]"), &idl) {
                    test(partial, &idl)
                } else {
                    test(anchored, &idl)
                };
            if attrs_match || id_match {
                remove.push(el);
            }
        }
    }
    for el in remove {
        if d.contains(el, main) {
            continue;
        }
        if d.tag(el) == "a" && sel!("h1, h2, h3, h4, h5, h6").closest(d, el).is_some() {
            continue;
        }
        let list = sel!(FOOTNOTE_LIST_SELECTORS);
        if list.matches(d, el) || list.first(d, el).is_some() {
            continue;
        }
        if d.parent(el)
            .is_some_and(|p| d.is_element(p) && list.matches(d, p))
        {
            continue;
        }
        if d.has_class(el, "footnote-backref") && sel!("#footnotes").closest(d, el).is_some() {
            continue;
        }
        if d.tag(el) == "button" && sel!("img, picture, video").first(d, el).is_some() {
            if let Some(parent) = d.parent(el) {
                for media in sel!("img, picture, video").all(d, el) {
                    d.insert_before(parent, media, Some(el));
                }
                d.remove(el);
            }
            continue;
        }
        if d.tag(el) == "button"
            && sel!("p, li, td, th, span, h1, h2, h3, h4, h5, h6")
                .closest(d, el)
                .is_some()
        {
            d.unwrap(el);
            continue;
        }
        d.remove(el);
    }
}

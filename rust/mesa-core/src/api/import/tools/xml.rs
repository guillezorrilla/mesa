//! Reading helpers over a parsed XML file. The parser refuses a DTD, so no entity can expand.
use sxd_document::{Package, dom::Element};

const INVALID: &str = "This XML is not well formed, or has a DTD.";

pub(super) fn parse(source: &str) -> Result<Package, String> {
    if source.len() > super::super::SOURCE_LIMIT {
        return Err("Import a definition up to 8 MiB.".into());
    }
    let package = sxd_document::parser::parse(source.trim()).map_err(|_| INVALID)?;
    let deep = depth(&package);
    if deep > 100 {
        return Err("This XML is nested too deeply.".into());
    }
    Ok(package)
}

fn depth(package: &Package) -> usize {
    let mut most = 0;
    let mut open: Vec<(Element<'_>, usize)> =
        root(package).ok().map(|r| (r, 1)).into_iter().collect();
    while let Some((element, level)) = open.pop() {
        most = most.max(level);
        open.extend(children(element).map(|child| (child, level + 1)));
    }
    most
}

pub(super) fn root(package: &Package) -> Result<Element<'_>, String> {
    let children = package.as_document().root().children();
    let root = children.into_iter().find_map(|child| child.element());
    root.ok_or_else(|| INVALID.into())
}

pub(super) fn children(element: Element<'_>) -> impl Iterator<Item = Element<'_>> {
    element
        .children()
        .into_iter()
        .filter_map(|child| child.element())
}

pub(super) fn named<'a>(element: Element<'a>, name: &'a str) -> impl Iterator<Item = Element<'a>> {
    children(element).filter(move |child| child.name().local_part() == name)
}

pub(super) fn child<'a>(element: Element<'a>, name: &'a str) -> Option<Element<'a>> {
    named(element, name).next()
}

pub(super) fn content(element: Element<'_>) -> String {
    let children = element.children().into_iter();
    children
        .filter_map(|child| child.text())
        .map(|text| text.text())
        .collect()
}

/// The text of a child, or nothing.
pub(super) fn value(element: Element<'_>, name: &str) -> String {
    children(element)
        .find(|child| child.name().local_part() == name)
        .map(content)
        .unwrap_or_default()
}

pub(super) fn attribute<'a>(element: Element<'a>, name: &str) -> &'a str {
    element.attribute_value(name).unwrap_or_default()
}

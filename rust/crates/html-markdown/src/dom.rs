//! The tree the converter works on: linkedom's nodes as htmlparser2 builds them, with the
//! operations Defuddle's standardize steps and Turndown use. Node 0 is `html`, 1 `head`, 2 `body`.

#[derive(Clone, Debug)]
pub enum Data {
    Element {
        tag: String,
        attrs: Vec<(String, String)>,
    },
    Text(String),
}

#[derive(Clone, Debug)]
pub struct Node {
    pub data: Data,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct Dom {
    pub nodes: Vec<Node>,
}

pub const BODY: usize = 2;

impl Dom {
    /// `<html><head></head><body></body></html>`.
    pub fn new() -> Dom {
        let mut dom = Dom { nodes: Vec::new() };
        let html = dom.element("html");
        let head = dom.element("head");
        let body = dom.element("body");
        dom.append(html, head);
        dom.append(html, body);
        dom
    }

    pub fn element(&mut self, tag: &str) -> usize {
        self.push(Data::Element {
            tag: tag.to_owned(),
            attrs: Vec::new(),
        })
    }

    pub fn text(&mut self, text: &str) -> usize {
        self.push(Data::Text(text.to_owned()))
    }

    fn push(&mut self, data: Data) -> usize {
        self.nodes.push(Node {
            data,
            parent: None,
            children: Vec::new(),
        });
        self.nodes.len() - 1
    }

    /// The lowercase tag name, or "" for a text node.
    pub fn tag(&self, id: usize) -> &str {
        match &self.nodes[id].data {
            Data::Element { tag, .. } => tag,
            Data::Text(_) => "",
        }
    }

    pub fn is_text(&self, id: usize) -> bool {
        matches!(self.nodes[id].data, Data::Text(_))
    }

    pub fn is_element(&self, id: usize) -> bool {
        !self.is_text(id)
    }

    /// A text node's data.
    pub fn data(&self, id: usize) -> &str {
        match &self.nodes[id].data {
            Data::Text(t) => t,
            Data::Element { .. } => "",
        }
    }

    pub fn set_data(&mut self, id: usize, text: String) {
        if let Data::Text(t) = &mut self.nodes[id].data {
            *t = text;
        }
    }

    pub fn attrs(&self, id: usize) -> &[(String, String)] {
        match &self.nodes[id].data {
            Data::Element { attrs, .. } => attrs,
            Data::Text(_) => &[],
        }
    }

    pub fn attr(&self, id: usize, name: &str) -> Option<&str> {
        self.attrs(id)
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    /// `setAttribute`: a value replaced in place, a new attribute last.
    /// setAttribute: linkedom puts a new attribute first.
    pub fn set_attr(&mut self, id: usize, name: &str, value: &str) {
        self.put_attr(id, name, value, 0);
    }

    /// An attribute as the parser reads it: a new one goes last.
    pub fn parsed_attr(&mut self, id: usize, name: &str, value: &str) {
        self.put_attr(id, name, value, usize::MAX);
    }

    fn put_attr(&mut self, id: usize, name: &str, value: &str, at: usize) {
        if let Data::Element { attrs, .. } = &mut self.nodes[id].data {
            match attrs.iter_mut().find(|(n, _)| n == name) {
                Some(a) => a.1 = value.to_owned(),
                None => attrs.insert(at.min(attrs.len()), (name.to_owned(), value.to_owned())),
            }
        }
    }

    pub fn remove_attr(&mut self, id: usize, name: &str) {
        if let Data::Element { attrs, .. } = &mut self.nodes[id].data {
            attrs.retain(|(n, _)| n != name);
        }
    }

    /// The class attribute's tokens (`classList`).
    pub fn has_class(&self, id: usize, class: &str) -> bool {
        self.attr(id, "class")
            .is_some_and(|c| c.split_ascii_whitespace().any(|t| t == class))
    }

    pub fn parent(&self, id: usize) -> Option<usize> {
        self.nodes[id].parent
    }

    /// `parentElement`: every parent here is an element.
    pub fn parent_element(&self, id: usize) -> Option<usize> {
        self.nodes[id].parent
    }

    pub fn children(&self, id: usize) -> Vec<usize> {
        self.nodes[id].children.clone()
    }

    pub fn element_children(&self, id: usize) -> Vec<usize> {
        self.nodes[id]
            .children
            .iter()
            .copied()
            .filter(|&c| self.is_element(c))
            .collect()
    }

    fn index(&self, id: usize) -> Option<(usize, usize)> {
        let parent = self.nodes[id].parent?;
        let at = self.nodes[parent].children.iter().position(|&c| c == id)?;
        Some((parent, at))
    }

    pub fn next_sibling(&self, id: usize) -> Option<usize> {
        let (parent, at) = self.index(id)?;
        self.nodes[parent].children.get(at + 1).copied()
    }

    pub fn prev_sibling(&self, id: usize) -> Option<usize> {
        let (parent, at) = self.index(id)?;
        at.checked_sub(1).map(|i| self.nodes[parent].children[i])
    }

    pub fn first_child(&self, id: usize) -> Option<usize> {
        self.nodes[id].children.first().copied()
    }

    pub fn last_child(&self, id: usize) -> Option<usize> {
        self.nodes[id].children.last().copied()
    }

    /// Takes `child` out of its parent.
    pub fn remove(&mut self, child: usize) {
        if let Some((parent, at)) = self.index(child) {
            self.nodes[parent].children.remove(at);
        }
        self.nodes[child].parent = None;
    }

    pub fn append(&mut self, parent: usize, child: usize) {
        self.remove(child);
        self.nodes[child].parent = Some(parent);
        self.nodes[parent].children.push(child);
    }

    /// `insertBefore(child, reference)`, at the end when there is no reference.
    pub fn insert_before(&mut self, parent: usize, child: usize, reference: Option<usize>) {
        if reference == Some(child) {
            return;
        }
        self.remove(child);
        let at = match reference {
            Some(r) => match self.nodes[parent].children.iter().position(|&c| c == r) {
                Some(at) => at,
                None => return,
            },
            None => self.nodes[parent].children.len(),
        };
        self.nodes[child].parent = Some(parent);
        self.nodes[parent].children.insert(at, child);
    }

    /// `replaceWith(...nodes)`: nothing for a node with no parent.
    pub fn replace_with(&mut self, old: usize, new: &[usize]) {
        let Some(parent) = self.nodes[old].parent else {
            return;
        };
        for &n in new {
            if n != old {
                self.insert_before(parent, n, Some(old));
            }
        }
        if !new.contains(&old) {
            self.remove(old);
        }
    }

    /// Moves every child of `el` before it and removes `el` (unwrap, or replaceWith a fragment).
    pub fn unwrap(&mut self, el: usize) {
        let children = self.children(el);
        self.replace_with(el, &children);
    }

    /// Elements under `id` in document order, `id` itself left out (`querySelectorAll('*')`).
    pub fn descendants(&self, id: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut stack: Vec<usize> = self.nodes[id].children.iter().rev().copied().collect();
        while let Some(n) = stack.pop() {
            if self.is_element(n) {
                out.push(n);
                stack.extend(self.nodes[n].children.iter().rev());
            }
        }
        out
    }

    /// `querySelectorAll(tags)`.
    pub fn select(&self, id: usize, tags: &[&str]) -> Vec<usize> {
        self.descendants(id)
            .into_iter()
            .filter(|&n| tags.contains(&self.tag(n)))
            .collect()
    }

    pub fn text_content(&self, id: usize) -> String {
        let mut out = String::new();
        self.collect_text(id, &mut out);
        out
    }

    fn collect_text(&self, id: usize, out: &mut String) {
        match &self.nodes[id].data {
            Data::Text(t) => out.push_str(t),
            Data::Element { .. } => {
                for &c in &self.nodes[id].children {
                    self.collect_text(c, out);
                }
            }
        }
    }

    /// `textContent = text`: the children replaced by one text node, none for "".
    pub fn set_text_content(&mut self, id: usize, text: &str) {
        for c in self.children(id) {
            self.remove(c);
        }
        if !text.is_empty() {
            let t = self.text(text);
            self.append(id, t);
        }
    }

    /// `normalize()`, deep: empty text nodes dropped, adjacent ones merged.
    pub fn normalize(&mut self, id: usize) {
        let mut kept: Vec<usize> = Vec::new();
        for c in self.children(id) {
            if self.is_text(c) {
                if self.data(c).is_empty() {
                    self.nodes[c].parent = None;
                    continue;
                }
                if let Some(&last) = kept.last()
                    && self.is_text(last)
                {
                    let joined = format!("{}{}", self.data(last), self.data(c));
                    self.set_data(last, joined);
                    self.nodes[c].parent = None;
                    continue;
                }
            } else {
                self.normalize(c);
            }
            kept.push(c);
        }
        self.nodes[id].children = kept;
    }

    /// Whether `other` is `id` or under it.
    pub fn contains(&self, id: usize, other: usize) -> bool {
        let mut n = Some(other);
        while let Some(x) = n {
            if x == id {
                return true;
            }
            n = self.nodes[x].parent;
        }
        false
    }

    /// `closest`: `id` or its nearest ancestor that `pred` holds for.
    pub fn closest(&self, id: usize, pred: impl Fn(usize) -> bool) -> Option<usize> {
        let mut n = Some(id);
        while let Some(x) = n {
            if self.is_element(x) && pred(x) {
                return Some(x);
            }
            n = self.nodes[x].parent;
        }
        None
    }

    /// A deep copy of `id` with no parent (`cloneNode(true)`).
    pub fn clone_node(&mut self, id: usize) -> usize {
        let data = self.nodes[id].data.clone();
        let copy = self.push(data);
        for c in self.children(id) {
            let cc = self.clone_node(c);
            self.append(copy, cc);
        }
        copy
    }

    /// A deep copy of `id` from `other`, here with no parent (`importNode`).
    pub fn adopt(&mut self, other: &Dom, id: usize) -> usize {
        let copy = self.push(other.nodes[id].data.clone());
        for &c in &other.nodes[id].children {
            let cc = self.adopt(other, c);
            self.append(copy, cc);
        }
        copy
    }

    /// `previousElementSibling`.
    pub fn prev_element(&self, id: usize) -> Option<usize> {
        let mut n = self.prev_sibling(id);
        while let Some(x) = n {
            if self.is_element(x) {
                return Some(x);
            }
            n = self.prev_sibling(x);
        }
        None
    }

    /// `nextElementSibling`.
    pub fn next_element(&self, id: usize) -> Option<usize> {
        let mut n = self.next_sibling(id);
        while let Some(x) = n {
            if self.is_element(x) {
                return Some(x);
            }
            n = self.next_sibling(x);
        }
        None
    }
}

impl Default for Dom {
    fn default() -> Self {
        Dom::new()
    }
}

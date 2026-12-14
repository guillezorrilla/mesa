//! The parts of the `yaml` npm package (2.9.1) Mesa's core uses, ported with the package's own
//! structure so each file reads beside its original: the lexer and parser (parse/), the
//! composer (compose/), the nodes and the document (nodes/, doc/).

#![forbid(unsafe_code)]

mod compose;
mod cst;
mod directives;
mod document;
mod edit;
mod errors;
mod lexer;
mod nodes;
mod parser;
mod scalar;
mod stringify;

pub use document::{Document, ToJsError, js_number, parse_document};
pub use edit::{create_node, stringify};
pub use errors::{LinePos, YamlError};
pub use js_json::Js;
pub use nodes::{Kind, Node, Pair, Scalar, ScalarType, Value};

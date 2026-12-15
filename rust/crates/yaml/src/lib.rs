//! The parts of the `yaml` npm package (2.9.1) Mesa's core uses, ported with the package's own
//! structure so each file reads beside its original: the lexer and parser (parse/), the composer
//! (compose/), the nodes, the document and its edits (nodes/, doc/), and the stringifier
//! (stringify/). port.rs is `src/lib/yaml-text.ts` over them; tests/cases.rs holds it to the
//! TypeScript's recorded answers.

mod compose;
mod cst;
mod directives;
mod document;
mod edit;
mod errors;
pub mod js;
mod lexer;
mod nodes;
mod parser;
mod scalar;
mod stringify;
mod yaml11;
pub use document::{Document, ToJsError, js_number, parse_document};
pub use edit::{create_node, stringify, write_text, write_units};
pub use errors::{LinePos, YamlError};
pub use js_json::Js;
pub use nodes::{Kind, Node, Pair, Scalar, ScalarType, Value as YamlValue};
pub mod port;
pub mod utf16;

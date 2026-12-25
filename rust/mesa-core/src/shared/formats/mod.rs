//! Texts that hold data, read and written as JavaScript's libraries do: JSON, YAML, TOML and base64url, and
//! the schemas a value is checked by.

pub mod base64url;
pub mod https_url;
pub mod js_json;
pub mod schema;
pub mod toml;
pub mod yaml;
pub mod yaml_list;

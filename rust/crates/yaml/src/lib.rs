//! The parts of the `yaml` npm package (2.9.1) Mesa's core uses, ported with the package's own
//! structure so each file reads beside its original: the lexer and parser (parse/), the composer
//! (compose/), the nodes, the document and its edits (nodes/, doc/), and the stringifier
//! (stringify/). port.rs is `src/lib/yaml-text.ts` over them, and the JS bindings below are
//! generated from its signatures by rust-anything (`rust-anything refresh` after changing them).

use napi_derive::napi;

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
pub mod wire;

#[allow(unused_imports)]
use serde_json::Value;
pub mod utf16;

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into())
}

#[allow(dead_code)]
fn run<T>(f: impl FnOnce() -> Result<T, String>) -> napi::Result<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(result) => result.map_err(napi::Error::from_reason),
        Err(payload) => Err(napi::Error::from_reason(format!(
            "Rust panic: {}",
            panic_message(&*payload)
        ))),
    }
}

/// `yamlValue`.
#[napi(js_name = "yamlValue")]
pub fn yaml_value(file: String, text: String) -> napi::Result<String> {
    run(move || {
        let out = port::yaml_value(file, text)?;
        crate::js::to_json(&out)
    })
}

/// `setYamlText`.
#[napi(js_name = "setYamlText")]
pub fn set_yaml_text(
    file: String,
    text: String,
    dotted: String,
    value: String,
) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::set_yaml_text(file, text, dotted, value)?;
        crate::js::to_json(&out)
    })
}

/// `yamlText`.
#[napi(js_name = "yamlText")]
pub fn yaml_text(data: String, header: Option<String>) -> napi::Result<String> {
    run(move || {
        let data = crate::js::from_json(&data)?;
        let out = port::yaml_text(data, header)?;
        Ok(out)
    })
}

// ---- the binary wire ------------------------------------------------------------------------

type WireBuffers = (
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint32Array,
);

thread_local! {
    static WIRE: std::cell::RefCell<Option<WireBuffers>> = const { std::cell::RefCell::new(None) };
    static PENDING: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
    static SCRATCH: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Registers the argument, result and argument-length buffers `index.cjs` uses.
#[napi(js_name = "rustAnythingWireInit")]
pub fn rust_anything_wire_init(
    input: napi::bindgen_prelude::Uint8Array,
    output: napi::bindgen_prelude::Uint8Array,
    mut len: napi::bindgen_prelude::Uint32Array,
) {
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        if let Some((_, _, old)) = w.as_mut() {
            // SAFETY: the call is synchronous; JS does not touch `wLen` until it returns.
            let old = unsafe { old.as_mut() };
            if let Some(owner) = old.get_mut(1) {
                *owner = 0;
            }
        }
        // SAFETY: the call is synchronous; JS does not touch `wLen` until it returns.
        if let Some(owner) = unsafe { len.as_mut() }.get_mut(1) {
            *owner = 1;
        }
        *w = Some((input, output, len));
    });
}

/// Copies a result that did not fit into the (now larger) result buffer.
#[napi(js_name = "rustAnythingWireFlush")]
pub fn rust_anything_wire_flush() -> f64 {
    let bytes = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        let Some((_, output, _)) = w.as_mut() else {
            return -1.0;
        };
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = bytes.len().min(out.len());
        out[..n].copy_from_slice(&bytes[..n]);
        n as f64
    })
}

/// Reads the argument bytes (`wLen[0]` of them), runs `f`, and writes its result; a negative
/// return is the size of a result that did not fit, kept for `rustAnythingWireFlush`.
fn wire_io(
    f: impl FnOnce(&mut wire::Reader, &mut wire::Writer) -> Result<(), String>,
) -> napi::Result<f64> {
    WIRE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some((input, output, len)) = guard.as_mut() else {
            return Err(napi::Error::from_reason(
                "rust-anything: the wire buffers are not registered",
            ));
        };
        let len = (len.first().copied().unwrap_or(0) as usize).min(input.len());
        let mut w = wire::Writer(SCRATCH.with(|s| std::mem::take(&mut *s.borrow_mut())));
        w.0.clear();
        let result = run(|| f(&mut wire::Reader::new(&input[..len]), &mut w));
        let keep = |w: wire::Writer| SCRATCH.with(|s| *s.borrow_mut() = w.0);
        match result {
            // A result of another shape than the TS type: JS runs the call through JSON.
            Err(e) if e.reason.starts_with(wire::MISMATCH) => {
                keep(w);
                return Ok(f64::NAN);
            }
            Err(e) => {
                keep(w);
                let mut m = wire::Writer::default();
                m.string16(&e.reason);
                // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
                let out = unsafe { output.as_mut() };
                if m.0.len() > out.len() {
                    return Err(e);
                }
                out[..m.0.len()].copy_from_slice(&m.0);
                return Ok(f64::INFINITY);
            }
            Ok(()) => {}
        }
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = w.0.len();
        if n > out.len() {
            PENDING.with(|p| *p.borrow_mut() = w.0);
            return Ok(-(n as f64));
        }
        out[..n].copy_from_slice(&w.0);
        keep(w);
        Ok(n as f64)
    })
}

static S_YAML_VALUE_OUT: wire::Schema = wire::Schema::Dyn;

/// `yamlValue` over the binary wire.
#[napi(js_name = "yamlValueWire")]
pub fn yaml_value_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let file: String = r.string16()?;
        let text: String = r.string16()?;
        let out = &port::yaml_value(file, text)?;
        wire::write_value(w, out, &S_YAML_VALUE_OUT)?;
        Ok(())
    })
}

static S_SET_YAML_TEXT_3: wire::Schema = wire::Schema::Dyn;
static S_SET_YAML_TEXT_OUT: wire::Schema =
    wire::Schema::Obj(&[("value", wire::Schema::Dyn), ("text", wire::Schema::Str16)]);

/// `setYamlText` over the binary wire.
#[napi(js_name = "setYamlTextWire")]
pub fn set_yaml_text_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let file: String = r.string16()?;
        let text: String = r.string16()?;
        let dotted: String = r.string16()?;
        let value: serde_json::Value = wire::read_value(r, &S_SET_YAML_TEXT_3)?;
        let out = &port::set_yaml_text(file, text, dotted, value)?;
        wire::write_value(w, out, &S_SET_YAML_TEXT_OUT)?;
        Ok(())
    })
}

static S_YAML_TEXT_0: wire::Schema = wire::Schema::Dyn;

/// `yamlText` over the binary wire.
#[napi(js_name = "yamlTextWire")]
pub fn yaml_text_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let data: serde_json::Value = wire::read_value(r, &S_YAML_TEXT_0)?;
        let header: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::yaml_text(data, header)?;
        w.string16(out);
        Ok(())
    })
}

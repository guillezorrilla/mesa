//! JS bindings for `src/help/usage.ts`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

pub mod js;
pub mod port;
pub mod wire;

#[allow(unused_imports)]
use serde_json::Value;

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

/// `flagWord`.
#[napi(js_name = "flagWord")]
pub fn flag_word(name: String, r#type: String) -> napi::Result<String> {
    run(move || {
        let r#type = crate::js::from_json(&r#type)?;
        let out = port::flag_word(name, r#type)?;
        crate::js::to_json(&out)
    })
}

/// `argWords`.
#[napi(js_name = "argWords")]
pub fn arg_words(command: String) -> napi::Result<String> {
    run(move || {
        let command = crate::js::from_json(&command)?;
        let out = port::arg_words(command)?;
        crate::js::to_json(&out)
    })
}

/// `usage`.
#[napi(js_name = "usage")]
pub fn usage(command: String) -> napi::Result<String> {
    run(move || {
        let command = crate::js::from_json(&command)?;
        let out = port::usage(command)?;
        crate::js::to_json(&out)
    })
}

/// `mainHelp`.
#[napi(js_name = "mainHelp")]
pub fn main_help(commands: String, globals: String) -> napi::Result<String> {
    run(move || {
        let commands = crate::js::from_json(&commands)?;
        let globals = crate::js::from_json(&globals)?;
        let out = port::main_help(commands, globals)?;
        Ok(out)
    })
}

/// `usageWithSubcommands`.
#[napi(js_name = "usageWithSubcommands")]
pub fn usage_with_subcommands(command: String, commands: String) -> napi::Result<String> {
    run(move || {
        let command = crate::js::from_json(&command)?;
        let commands = crate::js::from_json(&commands)?;
        let out = port::usage_with_subcommands(command, commands)?;
        Ok(out)
    })
}

/// `commandHelp`.
#[napi(js_name = "commandHelp")]
pub fn command_help(command: String, commands: String, globals: String) -> napi::Result<String> {
    run(move || {
        let command = crate::js::from_json(&command)?;
        let commands = crate::js::from_json(&commands)?;
        let globals = crate::js::from_json(&globals)?;
        let out = port::command_help(command, commands, globals)?;
        Ok(out)
    })
}

/// `groupUsage`.
#[napi(js_name = "groupUsage")]
pub fn group_usage(word: String, commands: String) -> napi::Result<String> {
    run(move || {
        let commands = crate::js::from_json(&commands)?;
        let out = port::group_usage(word, commands)?;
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

static S_FLAG_WORD_1: wire::Schema = wire::Schema::Dyn;
static S_FLAG_WORD_OUT: wire::Schema = wire::Schema::Dyn;

/// `flagWord` over the binary wire.
#[napi(js_name = "flagWordWire")]
pub fn flag_word_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let name: String = r.string16()?;
        let r#type: serde_json::Value = wire::read_value(r, &S_FLAG_WORD_1)?;
        let out = &port::flag_word(name, r#type)?;
        wire::write_value(w, out, &S_FLAG_WORD_OUT)?;
        Ok(())
    })
}

static S_ARG_WORDS_0: wire::Schema = wire::Schema::Dyn;
static S_ARG_WORDS_OUT: wire::Schema = wire::Schema::Dyn;

/// `argWords` over the binary wire.
#[napi(js_name = "argWordsWire")]
pub fn arg_words_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let command: serde_json::Value = wire::read_value(r, &S_ARG_WORDS_0)?;
        let out = &port::arg_words(command)?;
        wire::write_value(w, out, &S_ARG_WORDS_OUT)?;
        Ok(())
    })
}

static S_USAGE_0: wire::Schema = wire::Schema::Dyn;
static S_USAGE_OUT: wire::Schema = wire::Schema::Dyn;

/// `usage` over the binary wire.
#[napi(js_name = "usageWire")]
pub fn usage_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let command: serde_json::Value = wire::read_value(r, &S_USAGE_0)?;
        let out = &port::usage(command)?;
        wire::write_value(w, out, &S_USAGE_OUT)?;
        Ok(())
    })
}

static S_MAIN_HELP_0: wire::Schema = wire::Schema::Dyn;
static S_MAIN_HELP_1: wire::Schema = wire::Schema::Dyn;

/// `mainHelp` over the binary wire.
#[napi(js_name = "mainHelpWire")]
pub fn main_help_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let commands: serde_json::Value = wire::read_value(r, &S_MAIN_HELP_0)?;
        let globals: serde_json::Value = wire::read_value(r, &S_MAIN_HELP_1)?;
        let out = &port::main_help(commands, globals)?;
        w.string16(out);
        Ok(())
    })
}

static S_USAGE_WITH_SUBCOMMANDS_0: wire::Schema = wire::Schema::Dyn;
static S_USAGE_WITH_SUBCOMMANDS_1: wire::Schema = wire::Schema::Dyn;

/// `usageWithSubcommands` over the binary wire.
#[napi(js_name = "usageWithSubcommandsWire")]
pub fn usage_with_subcommands_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let command: serde_json::Value = wire::read_value(r, &S_USAGE_WITH_SUBCOMMANDS_0)?;
        let commands: serde_json::Value = wire::read_value(r, &S_USAGE_WITH_SUBCOMMANDS_1)?;
        let out = &port::usage_with_subcommands(command, commands)?;
        w.string16(out);
        Ok(())
    })
}

static S_COMMAND_HELP_0: wire::Schema = wire::Schema::Dyn;
static S_COMMAND_HELP_1: wire::Schema = wire::Schema::Dyn;
static S_COMMAND_HELP_2: wire::Schema = wire::Schema::Dyn;

/// `commandHelp` over the binary wire.
#[napi(js_name = "commandHelpWire")]
pub fn command_help_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let command: serde_json::Value = wire::read_value(r, &S_COMMAND_HELP_0)?;
        let commands: serde_json::Value = wire::read_value(r, &S_COMMAND_HELP_1)?;
        let globals: serde_json::Value = wire::read_value(r, &S_COMMAND_HELP_2)?;
        let out = &port::command_help(command, commands, globals)?;
        w.string16(out);
        Ok(())
    })
}

static S_GROUP_USAGE_1: wire::Schema = wire::Schema::Dyn;

/// `groupUsage` over the binary wire.
#[napi(js_name = "groupUsageWire")]
pub fn group_usage_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let word: String = r.string16()?;
        let commands: serde_json::Value = wire::read_value(r, &S_GROUP_USAGE_1)?;
        let out = &port::group_usage(word, commands)?;
        w.string16(out);
        Ok(())
    })
}

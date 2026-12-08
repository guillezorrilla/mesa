//! JS bindings for `src/lib/format.ts`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

pub mod js;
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

/// `counted`.
#[napi(js_name = "counted")]
pub fn counted(n: String, noun: String) -> napi::Result<String> {
    run(move || {
        let n = crate::js::from_json(&n)?;
        let out = port::counted(n, noun)?;
        Ok(out)
    })
}

/// `duration`.
#[napi(js_name = "duration")]
pub fn duration(seconds: f64) -> napi::Result<String> {
    run(move || {
        let out = port::duration(seconds)?;
        Ok(out)
    })
}

/// `usd`.
#[napi(js_name = "usd")]
pub fn usd(value: f64, places: Option<f64>) -> napi::Result<String> {
    run(move || {
        let out = port::usd(value, places)?;
        Ok(out)
    })
}

/// `money`.
#[napi(js_name = "money")]
pub fn money(value: String) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::money(value)?;
        Ok(out)
    })
}

/// `excludedNote`.
#[napi(js_name = "excludedNote")]
pub fn excluded_note(sessions: f64) -> napi::Result<String> {
    run(move || {
        let out = port::excluded_note(sessions)?;
        Ok(out)
    })
}

/// `unreadNote`.
#[napi(js_name = "unreadNote")]
pub fn unread_note(unread: String) -> napi::Result<String> {
    run(move || {
        let unread = crate::js::from_json(&unread)?;
        let out = port::unread_note(unread)?;
        Ok(out)
    })
}

/// `listPrice`.
#[napi(js_name = "listPrice")]
pub fn list_price(cost_usd: Option<f64>) -> napi::Result<String> {
    run(move || {
        let out = port::list_price(cost_usd)?;
        Ok(out)
    })
}

/// `odds`.
#[napi(js_name = "odds")]
pub fn odds(value: f64) -> napi::Result<String> {
    run(move || {
        let out = port::odds(value)?;
        Ok(out)
    })
}

/// `percent`.
#[napi(js_name = "percent")]
pub fn percent(share: f64) -> napi::Result<String> {
    run(move || {
        let out = port::percent(share)?;
        Ok(out)
    })
}

/// `formatBytes`.
#[napi(js_name = "formatBytes")]
pub fn format_bytes(bytes: f64) -> napi::Result<String> {
    run(move || {
        let out = port::format_bytes(bytes)?;
        Ok(out)
    })
}

/// `firstLine`.
#[napi(js_name = "firstLine")]
pub fn first_line(text: String) -> napi::Result<String> {
    run(move || {
        let out = port::first_line(text)?;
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

static S_COUNTED_0: wire::Schema = wire::Schema::Dyn;

/// `counted` over the binary wire.
#[napi(js_name = "countedWire")]
pub fn counted_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let n: serde_json::Value = wire::read_value(r, &S_COUNTED_0)?;
        let noun: String = r.string16()?;
        let out = &port::counted(n, noun)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

/// `duration` over the binary wire.
#[napi(js_name = "durationWire")]
pub fn duration_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let seconds: f64 = r.f64()?;
        let out = &port::duration(seconds)?;
        w.string16(out);
        Ok(())
    })
}

/// `usd` over the binary wire.
#[napi(js_name = "usdWire")]
pub fn usd_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: f64 = r.f64()?;
        let places: Option<f64> = r.opt_js(|r| r.f64())?;
        let out = &port::usd(value, places)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_MONEY_0: wire::Schema = wire::Schema::Dyn;

/// `money` over the binary wire.
#[napi(js_name = "moneyWire")]
pub fn money_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_MONEY_0)?;
        let out = &port::money(value)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

/// `excludedNote` over the binary wire.
#[napi(js_name = "excludedNoteWire")]
pub fn excluded_note_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let sessions: f64 = r.f64()?;
        let out = &port::excluded_note(sessions)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_UNREAD_NOTE_0: wire::Schema = wire::Schema::Dyn;

/// `unreadNote` over the binary wire.
#[napi(js_name = "unreadNoteWire")]
pub fn unread_note_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let unread: serde_json::Value = wire::read_value(r, &S_UNREAD_NOTE_0)?;
        let out = &port::unread_note(unread)?;
        w.string16(out);
        Ok(())
    })
}

/// `listPrice` over the binary wire.
#[napi(js_name = "listPriceWire")]
pub fn list_price_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let cost_usd: Option<f64> = r.opt_js(|r| r.f64())?;
        let out = &port::list_price(cost_usd)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

/// `odds` over the binary wire.
#[napi(js_name = "oddsWire")]
pub fn odds_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: f64 = r.f64()?;
        let out = &port::odds(value)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

/// `percent` over the binary wire.
#[napi(js_name = "percentWire")]
pub fn percent_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let share: f64 = r.f64()?;
        let out = &port::percent(share)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

/// `formatBytes` over the binary wire.
#[napi(js_name = "formatBytesWire")]
pub fn format_bytes_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let bytes: f64 = r.f64()?;
        let out = &port::format_bytes(bytes)?;
        w.string16(out);
        Ok(())
    })
}

/// `firstLine` over the binary wire.
#[napi(js_name = "firstLineWire")]
pub fn first_line_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let text: String = r.string16()?;
        let out = &port::first_line(text)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

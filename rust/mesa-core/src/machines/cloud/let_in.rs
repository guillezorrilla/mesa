//! `mesa machines let-in` (ADR-0060): this Mac's address, or the machine's, is another one now. Changes the one
//! rule of the machine's network to it, and signs in first when that is needed.

use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::machines::store;

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::context::person_only("Letting this Mac in")?;
    let machine = store::find(call.arg("name"))?;
    let name = &machine.name;
    let Some(mut made) = machine.made else {
        return Err(Failure::usage(format!(
            "Mesa did not make {name}, so it does not change who may reach it"
        )));
    };
    let cloud = made.cloud();
    let mut done = cloud.let_in(name, &mut made);
    if matches!(&done, Err(refused) if refused.why == "signed-out") {
        done = cloud.sign_in().and_then(|()| cloud.let_in(name, &mut made));
    }
    done.map_err(|refused| Failure::new("not_let_in", refused.message))?;
    store::keep_made(name, &made)?;
    let message = format!(
        "The network of {name} lets in SSH from {} alone.",
        cloud.words().only
    );
    Ok(say_data(
        call.json,
        &json!({"name": name, "message": message}),
        &message,
    ))
}

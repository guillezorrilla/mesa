//! The listener's LaunchAgent: installed, and started over, when Slack is connected, gone when it is not.

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::launch_agent::{Agent, Threw};
use crate::shared::self_path::me;
use crate::slack::mark;

/// The profile's LaunchAgent for the listener.
pub(crate) fn agent(call: &Call) -> Result<Agent, Failure> {
    Agent::slack(call).ok_or_else(|| Failure::internal("no home folder for the LaunchAgent"))
}

fn threw(Threw(code, message): Threw) -> Failure {
    Failure::new(code, message)
}

/// The LaunchAgent running from the start: a listener that ran reads the tokens kept now. `anew`
/// when the person connects, after which no mention was missed.
pub(crate) fn install(call: &Call, anew: bool) -> Result<(), Failure> {
    mark::retire(&mark::file(call), anew)
        .ok_or_else(|| Failure::internal("the listener's state could not be written"))?;
    let renewed = agent(call)?.renew(me().as_deref());
    let unknown = || Failure::internal("the Slack listener could not be installed");
    renewed.ok_or_else(unknown)?.map_err(threw)?;
    Ok(())
}

/// The LaunchAgent gone, and any listener told to end.
pub(crate) fn uninstall(call: &Call) -> Result<bool, Failure> {
    let agent = agent(call)?;
    let installed = agent.exists();
    if installed {
        agent.uninstall().map_err(threw)?;
    }
    mark::retire(&mark::file(call), true);
    Ok(installed)
}

//! Which open pull requests of a Bitbucket repository conflict, for the rules that wait for it: as the
//! Reviews list reads and keeps them, so a tick asks again only for what moved or is 10 minutes old.

use crate::cli::dispatch::Call;
use crate::prs::list::changed;
use crate::prs::list::pr::Listed;
use crate::prs::reach::bitbucket::LIMITED;

/// The number of each pull request whose conflicts are known, and whether it has any.
pub(crate) fn conflicts(call: &Call, repo: &str) -> Result<Vec<(f64, bool)>, &'static str> {
    let read = changed::read(&changed::Look {
        call,
        repo,
        done: false,
        fresh: false,
        waits: &Default::default(),
        asked: &Default::default(),
        shows: &|_, _| true,
    });
    let (Listed { prs, .. }, waited) = read.ok_or("timeout")?.map_err(|(reason, _)| reason)?;
    if waited {
        return Err(LIMITED);
    }
    let known = prs.iter();
    let known = known.filter_map(|pr| Some((pr.number.as_f64()?, pr.facts.conflict?)));
    Ok(known.collect())
}

//! What Mesa keeps itself of a machine that is not a name in the person's SSH config (ADR-0053): its
//! address, a key made for it alone and the key it answers with, in files of Mesa's own.

pub mod address;
pub mod askpass;
pub mod authorized;
pub mod key;

//! `mesa profile move`: chosen projects, with what belongs to them, copied into another profile of this
//! Mac (ADR-0047). It copies, checks the copy and leaves the original: `finish` removes that when the
//! person says so, and `undo` takes the copy back. Nothing of a project that was not chosen goes along
//! by itself, and nothing in the target is written over.

pub mod command;
mod company;
mod copy;
mod ends;
mod item;
mod journal;
mod key;
mod kinds;
pub(crate) mod machine;
mod names;
mod plan;
mod shelves;
mod side;
mod sort;
mod step;
mod words;

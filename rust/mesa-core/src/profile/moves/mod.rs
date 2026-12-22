//! `mesa profile move`: chosen projects, with what belongs to them, copied into another profile of this
//! Mac (ADR-0046). It copies, checks the copy and leaves the original: `finish` removes that when the
//! person says so, and `undo` takes the copy back. Nothing of a project that was not chosen goes along
//! by itself, and nothing in the target is written over.

mod bots;
pub mod command;
mod company;
mod copy;
mod ends;
mod files;
mod index;
mod item;
mod journal;
mod lists;
mod names;
mod notes;
mod plan;
mod receipts;
mod rest;
mod sessions;
mod side;
mod sort;
mod tickets;
mod usage;
mod whole;

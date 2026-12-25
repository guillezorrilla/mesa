//! What an agent asks once on a computer, before its first session gets to its goal (ADR-0050): its looks,
//! its maker's notes and terms, and whether it trusts a folder. On a machine nobody sees those pages, so the
//! person answers during the sign-in: one question of Mesa's about their projects' folders (trust.rs), and
//! the agent's own pages where they hold terms (welcome.rs).

pub mod trust;
pub mod welcome;

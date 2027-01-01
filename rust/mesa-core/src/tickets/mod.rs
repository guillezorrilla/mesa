//! Tickets: the providers (Jira, GitHub, Linear, ClickUp), views, items and starts from a ticket.

pub mod across;
mod activity;
pub mod clickup;
mod columns;
pub mod github;
pub mod item;
pub mod jira;
mod kept;
mod label;
pub mod last_project;
pub mod linear;
mod panel;
pub mod remarks;
mod scope_id;
pub mod scopes;
pub mod service;
pub mod start;
mod together;
pub mod views;

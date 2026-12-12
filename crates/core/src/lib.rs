//! Tomecraft core: everything that turns a PDF into printable signatures,
//! with no GUI attached.
//!
//! - [`layout`] decides which PDF pages are two-page spreads, where each is
//!   cut, and in what order they become book pages.
//! - [`imposition`] arranges book pages onto folded sheets (signatures).
//!
//! Both modules are pure and work on page numbers only; reading and writing
//! the actual PDF comes later and builds on them.

pub mod imposition;
pub mod layout;

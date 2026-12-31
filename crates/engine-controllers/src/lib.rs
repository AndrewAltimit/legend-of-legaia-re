//! The controllers of the desktop programs (the game window, the launcher, the
//! asset viewer and Legaia Explorer) and of the browser pages.
//!
//! [`Reader`] opens gilrs and hands out presses and held buttons in the index
//! spaces of [`legaia_engine_system::gamepad`]: W3C standard indices for a
//! controller whose buttons have names, the driver's numbers for one nobody
//! names. The caller folds both through its own table.
//!
//! - [`browser`]: the same index spaces from a browser's Gamepad API, without
//!   gilrs.
//! - [`watch`]: what each controller is, and which of its buttons mean what.
//! - [`fault`]: a panic inside gilrs is kept from ending the program.
//! - [`reopen`]: when the library is opened again, after a fault or to have a
//!   controller classed anew.
//!
//! Without the `read` feature, and on Android, only the types and the browser's
//! half are built.

pub mod browser;
pub mod fault;
pub mod reopen;
pub mod watch;

#[cfg(gilrs)]
mod reader;
#[cfg(gilrs)]
pub use reader::{PadEvent, Reader};

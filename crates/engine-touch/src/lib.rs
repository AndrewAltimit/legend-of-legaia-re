//! The on-screen controls of a host with a touch screen: where the buttons
//! sit ([`layout`]), which of them the fingers hold ([`pad`]), when they are
//! on the screen at all ([`visibility`]) and what they look like ([`art`]).
//!
//! No window, renderer or platform: a host feeds [`TouchEvent`]s in and reads
//! a PSX pad word and a list of quads out. The arrangement and the labels are
//! the browser play page's touch pad (`site/js/touch-pad.js`).

pub mod art;
pub mod layout;
pub mod pad;
pub mod visibility;

/// Where a finger is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Down,
    Move,
    Up,
    /// The system took the gesture away: the finger is gone, and whatever it
    /// was doing did not happen.
    Cancel,
}

/// One finger's change, in window pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchEvent {
    /// The finger, stable from its `Down` to its `Up`.
    pub id: i32,
    pub phase: Phase,
    pub x: f32,
    pub y: f32,
}

/// The window edges a camera cut-out or a rounded corner covers, in pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Insets {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

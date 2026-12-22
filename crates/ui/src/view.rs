//! The pan and zoom every picture-like view shares: the camera, the stage it is drawn on,
//! gliding between views, and the wheel and pinch that zoom them.
//!
//! Pure parts are tested without a browser. Nothing here knows about graph dots or map pins.

pub mod camera;
pub mod glide;
pub mod listen;
pub mod stage;
pub mod wheel;

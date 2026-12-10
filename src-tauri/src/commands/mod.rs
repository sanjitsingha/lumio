//! Frontend-callable commands. Each window may only call the commands its
//! capability file grants (see `capabilities/`).

pub mod ai;
pub mod capslock;
pub mod currency;
pub mod download_any;
pub mod auto_quit;
pub mod focus;
pub mod key_click;
pub mod screenshots;
pub mod search;
pub mod settings;
pub mod shortcuts;
pub mod snippets;
pub mod system;
pub mod updates;
pub mod window;

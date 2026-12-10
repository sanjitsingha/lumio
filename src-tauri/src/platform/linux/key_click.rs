//! Key Click is not on Linux yet. Its way there is AT-SPI, which lists what
//! can be clicked and presses it through its Action interface, also under
//! Wayland, where one app cannot click into another.

pub fn supported() -> bool {
    false
}

pub fn show() -> Result<(), String> {
    Err("Key Click is not available on Linux yet".into())
}

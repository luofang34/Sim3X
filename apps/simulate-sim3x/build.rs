//! Reserves the stack that the avionics need in a browser and on Windows.

use std::io::{self, Write};

fn main() -> io::Result<()> {
    let mut cargo = io::stdout().lock();
    writeln!(cargo, "cargo:rerun-if-changed=build.rs")?;
    // The linker's default for a browser is 1 MiB. The start and the steps of the avionics with
    // the navigator beside the display need about 0.9 MiB of that when they are optimized, before
    // the simulator around them has any, and more than all of it when they are not.
    if std::env::var("TARGET").as_deref() == Ok("wasm32-unknown-unknown") {
        writeln!(cargo, "cargo:rustc-link-arg-bins=-zstack-size=8388608")?;
    }
    // The first thread has 8 MiB on macOS and Linux, and on Windows what the program asks for.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let msvc = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
        let reserve = if msvc { "/STACK:" } else { "-Wl,--stack," };
        writeln!(cargo, "cargo:rustc-link-arg-bins={reserve}8388608")?;
    }
    Ok(())
}

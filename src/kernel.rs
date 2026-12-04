//! `--install-kernel`: sets up the Jupyter kernel in `editors/jupyter`.
//!
//! The kernel script is built into the binary, so it always matches this version.
//! It's written to `~/.grizzly`, then registers itself with the Jupyter of the
//! `python3` on PATH (`python` on Windows), along with this binary's path, so the
//! kernel doesn't depend on Jupyter's PATH.

use crate::EX_SOFTWARE;
use std::process::{Command, exit};

const SCRIPT: &str = include_str!("../editors/jupyter/grizzly_kernel.py");

pub fn install() {
    let Some(home) = std::env::home_dir() else {
        fail("can't find your home folder");
    };
    let path = home.join(".grizzly").join("grizzly_kernel.py");
    let written = std::fs::create_dir_all(path.parent().unwrap())
        .and_then(|()| std::fs::write(&path, SCRIPT));
    if let Err(e) = written {
        fail(&format!("can't write {}: {e}", path.display()));
    }

    let grizzly = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => fail(&format!("can't find the grizzly binary: {e}")),
    };

    let python = if cfg!(windows) { "python" } else { "python3" };
    match Command::new(python)
        .arg(&path)
        .arg("install")
        .arg(&grizzly)
        .status()
    {
        Ok(status) if status.success() => exit(0),
        // Python has already printed why, e.g. Jupyter isn't installed.
        Ok(status) => exit(status.code().unwrap_or(EX_SOFTWARE)),
        Err(e) => fail(&format!("can't run {python}: {e}")),
    }
}

fn fail(message: &str) -> ! {
    eprintln!("Error installing the Jupyter kernel: {message}");
    exit(EX_SOFTWARE);
}

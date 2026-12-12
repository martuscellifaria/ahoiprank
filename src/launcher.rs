use std::{
    process::Command,
};


pub fn launch(exec: &str) {
    let mut parts = exec.split_whitespace();
    let Some(prog) = parts.next() else { return };
    let _ = Command::new(prog).args(parts).spawn();
}

//! `ascribe preview --open`: the preview's address, opened in the system's
//! default browser by the program each system has for it. It starts that
//! program and connects to nothing (decision #981).

use std::io;
use std::process::{Command, Stdio};
use std::thread;

/// The program, and its arguments, that opens `url` in the default browser
/// on the system `os` names, as [`std::env::consts::OS`] does.
pub fn command(os: &str, url: &str) -> (&'static str, Vec<String>) {
    match os {
        // `start`'s first quoted argument is a window's title, so it's
        // given one, empty, and the address can't be taken for it.
        "windows" => (
            "cmd",
            vec![
                "/C".to_owned(),
                "start".to_owned(),
                String::new(),
                url.to_owned(),
            ],
        ),
        "macos" => ("open", vec![url.to_owned()]),
        _ => ("xdg-open", vec![url.to_owned()]),
    }
}

/// Opens `url` in the default browser, and lets the program that opens it
/// finish on a thread of its own.
///
/// # Errors
///
/// The program can't be started.
pub fn open(url: &str) -> io::Result<()> {
    let (program, args) = command(std::env::consts::OS, url);
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "http://127.0.0.1:4880/";

    #[test]
    fn each_system_opens_the_address_with_its_own_program() {
        assert_eq!(
            command("windows", URL),
            (
                "cmd",
                vec!["/C".into(), "start".into(), String::new(), URL.into()]
            )
        );
        assert_eq!(command("macos", URL), ("open", vec![URL.into()]));
        assert_eq!(command("linux", URL), ("xdg-open", vec![URL.into()]));
        assert_eq!(command("freebsd", URL), ("xdg-open", vec![URL.into()]));
    }
}

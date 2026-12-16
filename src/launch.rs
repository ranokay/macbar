//! Launching the configured editor, terminal actions and external targets.

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;

use rune::AppHandle;

use crate::mac;
use crate::settings::{Editor, Launch};
use crate::window::Window;

/// Runs the configured editor with these arguments and returns once it
/// started. A non-zero exit is reported to the window when it happens, so the
/// UI never waits on it.
pub fn open_in_editor(
    editor: &Editor,
    name: &str,
    args: &[OsString],
    app: Option<AppHandle<Window>>,
) -> io::Result<()> {
    let mut child = mac::spawn(
        Command::new(editor.program())
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null()),
    )?;
    let args = args.to_vec();
    let name = name.to_owned();
    thread::spawn(move || {
        let error = match child.wait() {
            Ok(status) if status.success() => return,
            Ok(status) => format!("{name} failed: {status}"),
            Err(err) => format!("{name} failed: {err}"),
        };
        eprintln!("macbar: {error}");
        if let Some(app) = app {
            app.update_if(move |window, tx| window.open_failed(&args, error, tx));
        }
    });
    Ok(())
}

/// Opens a URL, About link or log file with `/usr/bin/open` in the background.
pub fn open_background(target: impl Into<OsString>) {
    let target = target.into();
    thread::spawn(move || {
        if let Err(error) = open_with_system(&target) {
            eprintln!(
                "macbar: /usr/bin/open {} failed: {error}",
                target.to_string_lossy()
            );
        }
    });
}

/// Opens an About link or log file with `/usr/bin/open`.
pub fn open_external(target: &OsStr) {
    open_background(target.to_os_string());
}

fn open_with_system(target: &OsStr) -> io::Result<()> {
    let mut command = Command::new("/usr/bin/open");
    command.arg(target);
    wait_success(mac::spawn(&mut command)?)
}

fn wait_success(mut child: Child) -> io::Result<()> {
    let status = child.wait()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(status.to_string()))
    }
}

/// Starts an action as declared: an `open` target goes to `/usr/bin/open`;
/// a `run` argv is spawned directly, no shell, and outlives macbar. A failure
/// still names the `mac` command to run by hand, during quiet hours too: it
/// answers a click, so someone is there to read it.
pub fn start_terminal<F>(command: String, launch: Launch, post: F)
where
    F: Fn(&str, &str, &str) + Send + 'static,
{
    thread::spawn(move || {
        let result = match &launch {
            Launch::Open(target) => open_with_system(OsStr::new(target.as_str())),
            Launch::Run(argv) => run_directly(&argv.program, &argv.args),
        };
        if let Err(error) = result {
            eprintln!("macbar: {command} could not start: {error}");
            post(
                "macbar-open",
                "Could not start the command",
                &format!("Run `{command}` in a terminal."),
            );
        }
    });
}

fn run_directly(program: &Path, args: &[String]) -> io::Result<()> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    wait_success(mac::spawn(&mut command)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    use crate::settings::{Argv, Editor, EditorRun, NonEmpty};

    #[test]
    fn run_directly_waits_for_the_program_and_reports_its_status() {
        let args = ["-c".to_owned(), "exit 0".to_owned()];
        assert!(run_directly(Path::new("/bin/sh"), &args).is_ok());
        let failed = ["-c".to_owned(), "exit 7".to_owned()];
        assert!(run_directly(Path::new("/bin/sh"), &failed).is_err());
    }

    #[test]
    fn a_failed_start_posts_the_manual_command() {
        let argv = Argv::try_from(vec!["/nonexistent/macbar-test-program".to_owned()])
            .expect("absolute argv");
        let (sender, receiver) = mpsc::channel();
        start_terminal(
            "mac doctor".to_owned(),
            Launch::Run(argv),
            move |id, title, body| {
                sender
                    .send((id.to_owned(), title.to_owned(), body.to_owned()))
                    .expect("notice");
            },
        );
        let (id, title, body) = receiver
            .recv_timeout(Duration::from_secs(5))
            .expect("failure notice");
        assert_eq!(id, "macbar-open");
        assert_eq!(title, "Could not start the command");
        assert!(body.contains("mac doctor"), "{body}");
    }

    #[test]
    fn open_in_editor_reports_a_missing_program() {
        let editor = Editor {
            bundle_id: NonEmpty::try_from("test.editor".to_owned()).expect("bundle id"),
            run: EditorRun::try_from(vec![
                "/nonexistent/macbar-test-editor".to_owned(),
                "{file}".to_owned(),
            ])
            .expect("editor run"),
        };
        let error = open_in_editor(&editor, "Test", &[], None).expect_err("missing editor");
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }
}

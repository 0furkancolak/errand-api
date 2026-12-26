use std::io::Write;
use std::process::Stdio;

use crate::workspace::{Outcome, Workspace};

const USERS_FILE: &str = "requests/users.toml";

#[test]
fn saves_a_readable_private_file() {
    let workspace = Workspace::new();
    workspace.succeed(&["save", "users", "{{base_url}}/users", "-H", "Accept: text/plain", "-d", "a\nb"]);

    let path = workspace.dir.join(USERS_FILE);
    let text = std::fs::read_to_string(&path).unwrap();
    for expected in ["method = \"POST\"", "url = \"{{base_url}}/users\"", "\"Accept: text/plain\"", "a\nb"] {
        assert!(text.contains(expected), "{expected} is missing in {text}");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(path).unwrap().permissions().mode() & 0o777, 0o600);
    }
}

#[test]
fn lists_and_deletes() {
    let workspace = Workspace::new();
    assert!(workspace.succeed(&["list"]).stderr.contains("No saved requests"));

    workspace.succeed(&["save", "users", "http://h.test/?token=hunter2"]);
    workspace.succeed(&["save", "a", "http://h.test/", "-X", "delete"]);
    let listed = workspace.succeed(&["list"]).stdout;
    assert_eq!(listed, "a      DELETE   http://h.test/\nusers  GET      http://h.test/?token=***\n");

    workspace.succeed(&["delete", "users"]);
    assert!(!workspace.succeed(&["list"]).stdout.contains("users"));
    assert!(workspace.fail(&["delete", "users"]).contains("no saved request named `users`"));
}

#[test]
fn replaces_only_with_force() {
    let workspace = Workspace::new();
    workspace.succeed(&["save", "users", "http://first.test/"]);
    assert!(workspace.fail(&["save", "users", "http://second.test/"]).contains("already exists"));
    assert!(workspace.succeed(&["list"]).stdout.contains("first"));

    workspace.succeed(&["save", "users", "http://second.test/", "--force"]);
    assert!(workspace.succeed(&["list"]).stdout.contains("second"));
    let files = std::fs::read_dir(workspace.dir.join("requests")).unwrap().count();
    assert_eq!(files, 1, "a temporary file was left behind");
}

#[test]
fn reads_the_body_from_a_file_or_standard_input() {
    let workspace = Workspace::new();
    let body = workspace.write("body.json", "from a file");
    workspace.succeed(&["save", "users", "http://h.test/", "--body-file", &body]);
    assert!(std::fs::read_to_string(workspace.dir.join(USERS_FILE)).unwrap().contains("from a file"));

    let args = ["save", "users", "http://h.test/", "--body-file", "-", "--force"];
    let mut child = workspace.command(&args).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(b"from stdin").unwrap();
    assert!(Outcome::from(child.wait_with_output().unwrap()).success);
    assert!(std::fs::read_to_string(workspace.dir.join(USERS_FILE)).unwrap().contains("from stdin"));
}

#[test]
fn refuses_bad_input_and_writes_nothing() {
    let workspace = Workspace::new();
    let cases: &[(&[&str], &str)] = &[
        (&["save", "../x", "http://h.test/"], "invalid request name"),
        (&["save", "x", "h.test"], "http:// or https://"),
        (&["save", "x", "http://h.test/", "-H", "hunter2"], "Name: value"),
        (&["save", "x", "http://h.test/{{id"], "never closed"),
        (&["save", "x", "http://h.test/", "--body-file", "/no/such/file"], "/no/such/file"),
    ];
    for (args, expected) in cases {
        let message = workspace.fail(args);
        assert!(message.contains(expected), "{message}");
        assert!(!message.contains("hunter2"), "{message}");
    }
    assert!(!workspace.dir.join("requests").exists());
}

#[test]
fn a_broken_file_does_not_hide_the_others() {
    let workspace = Workspace::new();
    workspace.succeed(&["save", "good", "http://h.test/"]);
    workspace.write("requests/broken.toml", "method = \"GET\"\nheaders = \"Cookie: hunter2\"\n");

    let outcome = workspace.run(&["list"]);
    assert!(!outcome.success);
    assert!(outcome.stdout.contains("good"));
    assert!(outcome.stderr.contains("broken.toml") && outcome.stderr.contains("line 2"));
    assert!(!outcome.stderr.contains("hunter2"));
}

#[test]
fn hints_at_body_file_when_the_body_looks_like_a_curl_file() {
    let workspace = Workspace::new();
    let outcome = workspace.succeed(&["save", "users", "http://h.test/", "-d", "@body.json"]);
    assert!(outcome.stderr.contains("--body-file"), "{}", outcome.stderr);
    assert!(std::fs::read_to_string(workspace.dir.join(USERS_FILE)).unwrap().contains("@body.json"));

    for body in ["{\"a\": \"@b\"}", "@"] {
        assert_eq!(workspace.succeed(&["save", "users", "http://h.test/", "-d", body, "--force"]).stderr, "");
    }
    let file = workspace.write("body.txt", "@home");
    let args = ["save", "users", "http://h.test/", "--body-file", &file, "--force"];
    assert_eq!(workspace.succeed(&args).stderr, "");
}

#[test]
fn an_empty_folder_variable_is_named_in_the_error() {
    let workspace = Workspace::new();
    let output = workspace.command(&["list"]).env("ERRAND_API_DIR", "").output().unwrap();
    let outcome = Outcome::from(output);
    assert!(!outcome.success);
    assert!(outcome.stderr.contains("ERRAND_API_DIR is empty"), "{}", outcome.stderr);

    let dir = workspace.dir.to_str().unwrap();
    let output = workspace.command(&["list", "--dir", dir]).env("ERRAND_API_DIR", "").output().unwrap();
    assert!(Outcome::from(output).success);
}

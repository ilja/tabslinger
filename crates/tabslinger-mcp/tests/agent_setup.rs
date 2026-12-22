//! The setup commands as a shell reads them. They are apart from the socket tests: a child
//! process can inherit a socket that such a test is about to close.
#![cfg(unix)]

use std::process::Command;

use tabslinger_mcp::SetupChoice;

#[test]
fn a_shell_reads_the_quoted_path_back() {
    let odd = [
        "/Applications/TabSlinger.app/Contents/MacOS/tabslinger",
        "/Users/a b/My Apps/tabslinger",
        "/tmp/it's \"here\" $HOME `x` \\ ;&|*/tabslinger",
        "/tmp/é\nnew line/tabslinger",
    ];
    for path in odd {
        for choice in [SetupChoice::ClaudeCode, SetupChoice::Codex] {
            let command = choice.text(path);
            let (_, rest) = command.split_once(" -- ").expect("the command");
            let word = rest.strip_suffix(" mcp").expect("the argument");
            let run = Command::new("sh")
                .args(["-c", &format!("printf %s {word}")])
                .output()
                .expect("run sh");
            assert_eq!(String::from_utf8_lossy(&run.stdout), path, "{command}");
        }
    }
}

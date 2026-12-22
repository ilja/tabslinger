//! The texts a user gives to an agent so that it can reach the app.

use serde_json::json;

/// Who the setup text is for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SetupChoice {
    /// A prompt for any agent, which sets itself up.
    Prompt,
    ClaudeCode,
    Codex,
    /// The JSON that other MCP hosts read.
    Json,
}

impl SetupChoice {
    pub const ALL: [Self; 4] = [Self::Prompt, Self::ClaudeCode, Self::Codex, Self::Json];

    pub fn label(self) -> &'static str {
        match self {
            Self::Prompt => "Ask your agent",
            Self::ClaudeCode => "Claude Code",
            Self::Codex => "Codex",
            Self::Json => "Other apps",
        }
    }

    /// The text to copy, for the TabSlinger executable at `path`.
    pub fn text(self, path: &str) -> String {
        match self {
            Self::Prompt => format!(
                "Add a stdio MCP server named tabslinger to your own configuration, \
                 for all my projects.\n\
                 Command: {}\n\
                 Argument: \"mcp\"\n\
                 Tell me if I need to start a new session.\n\
                 Then test it with its get_outline tool, and change nothing in the song.",
                json!(path)
            ),
            Self::ClaudeCode => format!(
                "claude mcp add --scope user tabslinger -- {} mcp",
                shell_quote(path)
            ),
            Self::Codex => format!("codex mcp add tabslinger -- {} mcp", shell_quote(path)),
            Self::Json => format!(
                "{:#}",
                json!({"mcpServers": {"tabslinger": {"command": path, "args": ["mcp"]}}})
            ),
        }
    }
}

/// `word` as one word of a POSIX shell command.
fn shell_quote(word: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-".contains(c);
    if !word.is_empty() && word.chars().all(plain) {
        return word.to_owned();
    }
    format!("'{}'", word.replace('\'', r"'\''"))
}

/// What kind of place `path` is in, when the executable will not stay there.
pub fn passing_place(path: &str) -> Option<&'static str> {
    if path.contains("/AppTranslocation/") {
        return Some("a temporary copy that macOS made");
    }
    if path.starts_with("/Volumes/") {
        return Some("a disk image or a removable disk");
    }
    let parts: Vec<&str> = path.split('/').collect();
    let built = parts.iter().enumerate().any(|(at, part)| {
        // `target/release`, or `target/<triple>/release`.
        let below = parts.iter().skip(at + 1).take(2);
        *part == "target" && { below }.any(|name| matches!(*name, "debug" | "release"))
    });
    built.then_some("a build folder")
}

#[cfg(test)]
mod tests {
    use super::*;

    const ODD: [&str; 4] = [
        "/Applications/TabSlinger.app/Contents/MacOS/tabslinger",
        "/Users/a b/My Apps/tabslinger",
        "/tmp/it's \"here\" $HOME `x` \\ ;&|*/tabslinger",
        "/tmp/é\nnew line/tabslinger",
    ];

    #[test]
    fn each_choice_names_the_path_and_the_argument() {
        let path = "/opt/tabslinger";
        assert_eq!(
            SetupChoice::ClaudeCode.text(path),
            "claude mcp add --scope user tabslinger -- /opt/tabslinger mcp"
        );
        assert_eq!(
            SetupChoice::Codex.text(path),
            "codex mcp add tabslinger -- /opt/tabslinger mcp"
        );
        let prompt = SetupChoice::Prompt.text(path);
        for part in [
            "named tabslinger",
            "Command: \"/opt/tabslinger\"",
            "Argument: \"mcp\"",
            "for all my projects",
            "new session",
            "get_outline",
            "change nothing",
        ] {
            assert!(prompt.contains(part), "{part}: {prompt}");
        }
    }

    #[test]
    fn the_json_parses_back_to_the_same_path() {
        for path in ODD {
            let value: serde_json::Value =
                serde_json::from_str(&SetupChoice::Json.text(path)).unwrap();
            let server = &value["mcpServers"]["tabslinger"];
            assert_eq!(server["command"], path);
            assert_eq!(server["args"], json!(["mcp"]));
        }
    }

    #[test]
    fn only_passing_places_are_named() {
        for path in [
            "/private/var/folders/x/T/AppTranslocation/1/d/TabSlinger.app/Contents/MacOS/tabslinger",
            "/Volumes/TabSlinger/TabSlinger.app/Contents/MacOS/tabslinger",
            "/home/a/tabslinger/target/debug/tabslinger",
            "/home/a/tabslinger/target/aarch64-apple-darwin/release/tabslinger",
        ] {
            assert!(passing_place(path).is_some(), "{path}");
        }
        for path in [
            "/Applications/TabSlinger.app/Contents/MacOS/tabslinger",
            "/usr/local/bin/tabslinger",
            "/home/target/bin/tabslinger",
        ] {
            assert_eq!(passing_place(path), None, "{path}");
        }
    }
}

//! The technique, mark, tuplet and time tools, one family at a time.

use serde_json::{Value, json};
use tabslinger_core::{OpenDocument, sample_song};
use tabslinger_mcp::{ToolReply, call_tool};

/// The sample song and calls that keep its revision.
struct Agent(OpenDocument);

impl Agent {
    fn new() -> Self {
        Self(OpenDocument::new(sample_song()))
    }

    fn call(&mut self, tool: &str, args: Value) -> ToolReply {
        let mut arguments = args.as_object().expect("object args").clone();
        arguments.insert("document".into(), json!("d1"));
        arguments.insert(
            "expected_revision".into(),
            json!(self.0.document().revision()),
        );
        call_tool(&mut self.0, true, tool, arguments)
    }

    fn edit(&mut self, tool: &str, args: Value) -> Value {
        let reply = self.call(tool, args);
        assert!(!reply.is_error, "{tool}: {}", reply.result);
        reply.result
    }

    fn refuse(&mut self, tool: &str, args: Value) -> String {
        let reply = self.call(tool, args);
        assert!(reply.is_error, "{tool}: {}", reply.result);
        reply.result["code"].as_str().expect("a code").to_string()
    }

    /// The get_bars lines of one bar, without the header lines.
    fn bar(&mut self, bar: u32) -> Vec<String> {
        let args = json!({"first_bar": bar, "last_bar": bar});
        let reply = call_tool(
            &mut self.0,
            true,
            "get_bars",
            args.as_object().expect("object args").clone(),
        );
        let text = reply.result["text"].as_str().expect("text");
        text.lines().skip(3).map(str::to_string).collect()
    }
}

#[test]
fn tuplet_and_time_tools_reshape_a_bar() {
    let mut agent = Agent::new();
    agent.edit(
        "make_tuplet",
        json!({"bar": 1, "pos": "0", "to_pos": "1/4", "tuplet": "3:2"}),
    );
    assert_eq!(agent.bar(1)[0], "pos 0 length 1/8 tuplet 3:2 notes 5:9");
    agent.edit("remove_tuplet", json!({"bar": 1, "pos": "1/12"}));
    assert_eq!(agent.bar(1)[1], "pos 1/8 length 1/8 notes 4:7");

    let reply = agent.edit(
        "insert_time",
        json!({"bar": 2, "pos": "1/2", "length": "1/8"}),
    );
    assert_eq!(reply["replaced"][0]["at"]["pos"], "3/4");
    assert_eq!(agent.bar(2)[1], "pos 1/2 length 1/8 rest");
    agent.edit(
        "delete_time",
        json!({"bar": 2, "pos": "1/2", "length": "1/8"}),
    );
    assert_eq!(agent.bar(2)[1], "pos 1/2 length 1/8 notes 3:7");

    let nested = agent.edit(
        "write_beat",
        json!({"bar": 8, "pos": "0", "length": "1/8", "tuplet": "3:2/5:4", "notes": []}),
    );
    assert_eq!(nested["changed"], true);
    assert_eq!(agent.bar(8)[0], "pos 0 length 1/8 tuplet 3:2/5:4 rest");

    assert_eq!(
        agent.refuse("remove_tuplet", json!({"bar": 1, "pos": "0"})),
        "no_tuplet"
    );
    assert_eq!(
        agent.refuse(
            "write_beat",
            json!({"bar": 1, "pos": "0", "length": "1/8", "tuplet": "40:2"})
        ),
        "invalid_arguments"
    );
}

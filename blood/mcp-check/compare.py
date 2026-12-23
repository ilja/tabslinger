"""Feeds the same lines to the Rust bridge and to that of the Blood app and compares what they answer,
before a scripted app, before the real tools of Rust and before the whole Blood app in a window that
never shows.

    cargo build -p tabslinger                                 # in the repository
    cargo build --release                                     # in blood/oracle
    blood build --release app.main -o /tmp/tabslinger         # in blood
    python3 mcp-check/compare.py ../target/debug/tabslinger /tmp/tabslinger oracle/target/release/oracle

Every socket is in a new private directory; the one of the user's app is never touched.
"""

import json
import os
import re
import socket
import subprocess
import sys
import tempfile
import threading
import time

RUST, BLOOD, ORACLE = (os.path.abspath(path) for path in sys.argv[1:4])
WORK = tempfile.mkdtemp(prefix="tsm-", dir="/tmp")
SONGS = os.path.join(WORK, "songs")
PAUSE = 0.02

INITIALIZE = '{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","title":"T","version":"1"}}}'
INITIALIZED = '{"jsonrpc":"2.0","method":"notifications/initialized"}'
META = '"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientInfo":{"name":"new","version":"1"},"io.modelcontextprotocol/clientCapabilities":{}}'

# What the app answers, by tool; the rest is echoed.
REPLIES = {
    "get_bars": b'{"v":1,"is_error":false,"result":{"text":"track 1\\n","b":1,"a":[1.0,1e2,-0]}}\n',
    "get_cursor": b'{"v":1,"is_error":false,"result":[1,2]}\n',
    "validate": b'{"v":1,"is_error":true,"result":"x"}\n',
    "get_history": b'{"v":2,"is_error":false,"result":{}}\n',
    "write_beat": b"nonsense\n",
    "set_note": b'{"v":1,"is_error":false,"result":{}}',
    "delete_note": b"",
    "set_duration": b'{"v":1,"is_error":false,"result":null}\n',
    "delete_beat": b'{"v":1,"is_error":false,"result":{"text":5}}\n',
    "set_tie": b'{"v":1,"is_error":false}\n',
}


def call(number, tool, arguments="{}", more=""):
    return '{"jsonrpc":"2.0","id":%s,"method":"tools/call","params":{"name":"%s","arguments":%s%s}}' % (number, tool, arguments, more)


class App:
    """A scripted app. It keeps what the bridge sent it."""

    def __init__(self, path):
        os.makedirs(os.path.dirname(path), mode=0o700)
        self.heard, self.clients = [], []
        self.listener = socket.socket(socket.AF_UNIX)
        self.listener.bind(path)
        self.listener.listen(64)
        threading.Thread(target=self.accept, daemon=True).start()

    def accept(self):
        while True:
            try:
                connection, _ = self.listener.accept()
            except OSError:
                return
            threading.Thread(target=self.answer, args=(connection,), daemon=True).start()

    def answer(self, connection):
        line = b""
        while not line.endswith(b"\n"):
            piece = connection.recv(1 << 16)
            if not piece:
                break
            line += piece
        request = json.loads(line)
        if request["tool"] == "agent_presence":
            self.clients.append(line)
            connection.recv(1)
        else:
            self.heard.append(line)
            if request["tool"] == "set_tempo":
                time.sleep(0.3)
            reply = {"v": 1, "is_error": False, "result": request}
            connection.sendall(REPLIES.get(request["tool"], json.dumps(reply).encode() + b"\n"))
        connection.close()


class Program:
    """The real tools without a window: the oracle's, or the Blood app."""

    heard, clients = [], []

    def __init__(self, command, path):
        environment = {**os.environ, "HOME": WORK, "TABSLINGER_MCP_SOCKET": path}
        self.process = subprocess.Popen(command, stderr=subprocess.DEVNULL, env=environment)
        while not os.path.exists(path):
            time.sleep(0.01)
        self.listener = self

    def close(self):
        self.process.kill()
        self.process.wait()


def run(command, lines, path, pause=PAUSE):
    environment = {"HOME": WORK, "TABSLINGER_MCP_SOCKET": path, "PATH": "/usr/bin:/bin"}
    bridge = subprocess.Popen(
        command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env=environment
    )
    replies = []
    reader = threading.Thread(target=lambda: replies.extend(bridge.stdout), daemon=True)
    reader.start()
    try:
        for line in lines:
            bridge.stdin.write((line if isinstance(line, bytes) else line.encode()) + b"\n")
            bridge.stdin.flush()
            time.sleep(pause)
        bridge.stdin.close()
    except BrokenPipeError:
        pass
    code = bridge.wait(timeout=40)
    reader.join()
    return replies, code


def both(name, lines, with_app=False, pause=PAUSE, any_order=False):
    found = []
    for kind, command in (("rust", [RUST, "mcp"]), ("blood", [BLOOD, "mcp"])):
        directory = tempfile.mkdtemp(dir=WORK)
        path = os.path.join(directory, "app", "mcp.sock")
        app = with_app(path) if with_app else None
        replies, code = run(command, lines, path, pause)
        if any_order:
            replies.sort()
        found.append((replies, code, sorted(app.heard) if app else [], app.clients if app else []))
        if app:
            app.listener.close()
    rust, blood = found
    same = rust == blood
    print(("same   " if same else "DIFFERS"), name, "(%d replies)" % len(rust[0]))
    if not same:
        for left, right in zip(rust, blood):
            if left != right:
                if isinstance(left, list) and isinstance(right, list):
                    left, right = [l for l in left if l not in right], [r for r in right if r not in left]
                print("  only rust :", str(left)[:1500])
                print("  only blood:", str(right)[:1500])
    return same


def edit(number, tool, revision, more="", document="d1"):
    return call(number, tool, '{"document":"%s","expected_revision":%d%s}' % (document, revision, "," + more if more else ""))


def song_calls():
    """An agent reads, edits, plays and saves; some of its calls are wrong."""
    solo, other = os.path.join(SONGS, "solo.tabslinger"), os.path.join(SONGS, "notes.tabslinger")
    beat = '"bar":1,"pos":"0","length":"1/4","notes":[{"string":1,"fret":3}]'
    steps = '"steps":[{"tool":"set_tempo","bpm":90},{"tool":"write_beat",%s},{"tool":"get_bars","last_bar":1}]' % beat
    return [
        call(1, "get_outline"),
        edit(2, "write_beat", 0, beat),
        call(3, "get_bars", '{"first_bar":1,"last_bar":2}'),
        call(4, "get_bars", '{"format":"json"}'),
        call(5, "set_tempo", '{"bpm":90}'),
        edit(6, "set_tempo", 0, '"bpm":90'),
        edit(7, "set_tempo", 1, '"bpm":90', "d5"),
        edit(8, "set_tempo", 1, '"bpm":90,"beats":4'),
        edit(9, "undo", 1),
        edit(10, "redo", 2, '"revision":1'),
        edit(11, "batch", 3, steps + ',"dry_run":true'),
        edit(12, "batch", 3, steps),
        edit(13, "batch", 4, '"steps":[{"tool":"set_tempo","bpm":70},{"tool":"delete_beat","bar":99,"pos":"0"}]'),
        edit(14, "set_note", 4, '"bar":2,"pos":"3/8","string":1,"fret":5'),
        call(15, "validate"),
        call(16, "get_history"),
        call(17, "get_cursor"),
        call(18, "play", '{"from_bar":2}'),
        call(19, "play", '{"from_bar":99}'),
        call(20, "get_playback"),
        call(21, "stop_playback"),
        edit(22, "export_audio", 4, '"path":"%s/a.wav"' % SONGS),
        edit(23, "save", 4),
        edit(24, "new_document", 4),
        edit(25, "save_as", 4, '"path":"%s","overwrite":true' % other),
        edit(26, "save_as", 4, '"path":"%s"' % solo),
        edit(27, "save_as", 4, '"path":"%s"' % solo),
        edit(28, "save", 4),
        edit(29, "new_document", 4),
        edit(30, "add_track", 0, '"name":"Bass"', "d2"),
        edit(31, "open", 1, '"path":"%s"' % solo, "d2"),
        edit(32, "undo", 1, "", "d2"),
        edit(33, "save_as", 2, '"path":"%s/none/a.tabslinger"' % SONGS, "d2"),
        edit(34, "save_as", 2, '"path":"%s/b.tabslinger"' % SONGS, "d2"),
        edit(35, "open", 2, '"path":"%s"' % solo, "d2"),
        call(36, "get_outline"),
        edit(37, "open", 0, '"path":"%s"' % other, "d3"),
        call(38, "nothing"),
    ]


def with_real_tools(lines):
    """Both bridges before both apps: four times the same replies, and the same files."""
    found = {}
    for app in (ORACLE, BLOOD):
        for command in ([RUST, "mcp"], [BLOOD, "mcp"]):
            subprocess.run(["rm", "-rf", SONGS], check=True)
            os.makedirs(SONGS)
            with open(os.path.join(SONGS, "notes.tabslinger"), "w") as file:
                file.write("hello")
            path = os.path.join(tempfile.mkdtemp(dir=WORK), "app", "mcp.sock")
            program = Program([app, "app", path] if app == ORACLE else [app, "--serve", "--scene", "sample"], path)
            replies, code = run_in_turn(command, lines, path)
            program.close()
            files = {name: open(os.path.join(SONGS, name), "rb").read() for name in sorted(os.listdir(SONGS))}
            pair = "%s bridge, %s app" % ("Blood" if command[0] == BLOOD else "Rust", "Blood" if app == BLOOD else "Rust")
            # The port has words of its own for what is wrong with JSON.
            # The oracle has no player: what the app answers while it plays and exports is held against
            # the Rust app by a test of `app`.
            replies = [b'{"no":"sound"}' if re.search(rb'"id":(18|20|22),', line) else line for line in replies]
            if app == BLOOD and not files.pop("a.wav", b"").startswith(b"RIFF"):
                replies.append(b"no sound file")
            replies = [re.sub(rb"(is not a TabSlinger document: ).*?( at line)", rb"\1~\2", line) for line in replies]
            found[pair] = [*replies, code, files]
    first = found["Rust bridge, Rust app"]
    refused = sum(json.loads(line)["result"].get("isError", False) for line in first[1:-2] if "result" in json.loads(line))
    print("       a session with the real tools: %d replies, %d of them refusals" % (len(first) - 2, refused))
    same = len(first) - 2 == len(lines) - 1
    for pair, replies in found.items():
        alike = replies == first
        same = same and alike
        print("same   " if alike else "DIFFERS", pair)
        for left, right in zip(first, replies):
            if left != right:
                print("  Rust       :", str(left)[:1500])
                print("  this pair  :", str(right)[:1500])
    return same


def run_in_turn(command, lines, path):
    """As `run`, but each request waits for the reply to the one before: they are about revisions."""
    environment = {"HOME": WORK, "TABSLINGER_MCP_SOCKET": path, "PATH": "/usr/bin:/bin"}
    bridge = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env=environment)
    replies = []
    for line in lines:
        bridge.stdin.write(line.encode() + b"\n")
        bridge.stdin.flush()
        if '"id"' in line:
            replies.append(bridge.stdout.readline())
    bridge.stdin.close()
    replies += bridge.stdout
    return replies, bridge.wait(timeout=40)


def main():
    start = [INITIALIZE, INITIALIZED]
    inline = [call(1, "get_bars", more="," + META), call(2, "get_cursor", more="," + META), '{"jsonrpc":"2.0","id":3,"method":"tools/list","params":{%s}}' % META]
    letters = "x" * (1 << 20)
    results = [
        both("no session", []),
        both("no session, only a ping", ['{"jsonrpc":"2.0","id":1,"method":"ping"}']),
        both("the list of tools", start + ['{"jsonrpc":"2.0","id":1,"method":"tools/list"}']),
        both("no app", start + [call(1, "get_outline"), call(2, "nothing")]),
        both("replies of the app", start + [call(n, tool) for n, tool in enumerate(REPLIES)], App),
        both(
            "arguments on their way",
            start
            + [
                call(1, "get_outline", '{"b":1.0,"a":{"d":[1e3,-0,"\\u00e9\\n"],"c":null},"b":2}'),
                call('"text \\u00e9"', "get_outline"),
                call(3, "get_outline", '{"x":"%s"}' % letters[:-8]),
                call(4, "get_outline", '{"x":"%s"}' % letters[:-7]),
            ],
            App,
            0.3,
        ),
        both("a client without a handshake", inline, App),
        both(
            "a slow call and a quick one",
            start + [call(1, "set_tempo"), call(2, "get_outline"), '{"jsonrpc":"2.0","id":3,"method":"ping"}'],
            App,
        ),
        both(
            "a cancelled call",
            start + [call(1, "set_tempo"), '{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":1}}', call(2, "get_outline")],
            App,
        ),
        both("many calls at once", start + [call(n, "get_outline", '{"n":%d}' % n) for n in range(50)], App, 0, True),
        both("a client that leaves during a call", start + [call(1, "set_tempo")], App, 0),
        both(
            "a line that is too long",
            start
            + [
                '{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"get_outline","arguments":{"x":"%s"}}}' % (letters * 17),
                '{"jsonrpc":"2.0","params":{"x":"%s"},"id":8,"method":"ping"}' % (letters * 17),
                '{"jsonrpc":"2.0","id":9,"method":"ping"}',
            ],
            False,
            0.5,
        ),
        both("bytes that are no text", start + [b'{"jsonrpc":"2.0","id":1,"method":"\xff"}', b"\xff\xfe", '{"jsonrpc":"2.0","id":2,"method":"ping"}']),
    ]
    results.append(with_real_tools(start + song_calls()))
    subprocess.run(["rm", "-r", WORK], check=True)
    return 0 if all(results) else 1


if __name__ == "__main__":
    sys.exit(main())

"""Feeds the same lines to the Rust bridge and to the Blood one and compares what they answer.

    cargo build -p tabslinger                                 # in the repository
    cargo build --release                                     # in blood/oracle
    blood build mcp_check.main -o /tmp/mcp_check              # in blood
    python3 mcp-check/compare.py ../target/debug/tabslinger /tmp/mcp_check oracle/target/release/oracle

Every socket is in a new private directory; the one of the user's app is never touched.
"""

import json
import os
import socket
import subprocess
import sys
import tempfile
import threading
import time

RUST, BLOOD, ORACLE = (os.path.abspath(path) for path in sys.argv[1:4])
WORK = tempfile.mkdtemp(prefix="tsm-", dir="/tmp")
TOOLS = os.path.join(WORK, "tools.json")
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
    """The socket server of Rust, with the real tools, or that of Blood, which echoes."""

    heard, clients = [], []

    def __init__(self, command, path):
        self.process = subprocess.Popen(command + [path], stderr=subprocess.DEVNULL)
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
    for kind, command in (("rust", [RUST, "mcp"]), ("blood", [BLOOD, "bridge", TOOLS])):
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


def main():
    # The tools come from Rust until they are ported.
    listing, _ = run([RUST, "mcp"], [INITIALIZE, INITIALIZED, '{"jsonrpc":"2.0","id":1,"method":"tools/list"}'], os.path.join(WORK, "none"))
    with open(TOOLS, "wb") as file:
        file.write(listing[1])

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
    edits = start + [
        call(1, "get_outline"),
        call(2, "write_beat", '{"document":"d1","expected_revision":0,"bar":1,"pos":"0","length":"1/4","notes":[{"string":1,"fret":3}]}'),
        call(3, "get_bars", '{"first_bar":1,"last_bar":2}'),
        call(4, "set_tempo", '{"bpm":90}'),
        call(5, "undo", '{"document":"d1","expected_revision":1}'),
    ]
    results.append(both("the app of Rust", edits, lambda path: Program([ORACLE, "app"], path)))
    results.append(both("the app of Blood", edits, lambda path: Program([BLOOD, "app"], path)))
    subprocess.run(["rm", "-r", WORK], check=True)
    return 0 if all(results) else 1


if __name__ == "__main__":
    sys.exit(main())

# Electric Den https://github.com/bboxy450/bboxy450-den
# Keep credit attached https://github.com/bboxy450/bboxy450-den/blob/main/ATTRIBUTION.md
import json
import os
import subprocess
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

exe = Path(sys.argv[1]).resolve()
sample = """module tests.Profiles
grimoire Profiles {
  intent "Test profile inheritance."
  profile "anthropic-opus"
  model "mock-v1"
  effort "low"
  step Ping {
    run "Executor"
    gives "reply"
    check "The reply is EDEN_OK."
  }
}
"""
seen = []
prompts = []


# Adapted from bboxy450-harness tests/fixtures/acp-agent/fake_agent.py
# https://github.com/bboxy450/bboxy450-harness
def agent():
    for line in sys.stdin:
        request = json.loads(line)
        method = request.get("method")
        if "id" not in request:
            continue
        if method == "initialize":
            result = {"protocolVersion": 1, "agentCapabilities": {}}
        elif method == "session/new":
            result = {"sessionId": "private"}
        elif method == "session/prompt":
            (Path.home() / "received.json").write_text(json.dumps(request["params"]["prompt"]))
            update = {"sessionUpdate": "agent_message_chunk",
                      "content": {"type": "text", "text": "ACP_OK"}}
            print(json.dumps({"jsonrpc": "2.0", "method": "session/update",
                              "params": {"sessionId": "private", "update": update}}), flush=True)
            result = {"stopReason": "end_turn"}
        else:
            raise AssertionError(method)
        print(json.dumps({"jsonrpc": "2.0", "id": request["id"], "result": result}), flush=True)


if sys.argv[1] == "agent":
    agent()
    sys.exit(0)


class Provider(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        prompts.append(json.dumps(body["messages"]))
        seen.append((self.path, self.headers.get("x-api-key") == "fixture",
                     body["model"], body.get("output_config")))
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        # Adapted from bboxy450-harness tests/fixtures/sse/anthropic/text.sse
        # https://github.com/bboxy450/bboxy450-harness
        events = [
            ("message_start", dict(message=dict(id="msg_ping", type="message", role="assistant",
                 content=[], model=body["model"], usage=dict(input_tokens=10, output_tokens=0)))),
            ("content_block_start", dict(index=0, content_block=dict(type="text", text=""))),
            ("content_block_delta", dict(index=0, delta=dict(type="text_delta", text=getattr(self.server,"answer","EDEN_OK")))),
            ("content_block_stop", dict(index=0)),
            ("message_delta", dict(delta=dict(stop_reason="end_turn"), usage=dict(output_tokens=2))),
            ("message_stop", {}),
        ]
        for event, fields in events:
            data = json.dumps(dict(type=event, **fields))
            self.wfile.write(f"event: {event}\ndata: {data}\n\n".encode())


with tempfile.TemporaryDirectory(dir="/tmp" if os.name == "posix" else None) as home:
    root = Path(home)
    file = root / "Ping.den"

    def call(*args, expected=0):
        p = subprocess.run([exe, *args], cwd=root, env=dict(os.environ, HOME=home, USERPROFILE=home),
                           capture_output=True, text=True, timeout=30)
        assert p.returncode == expected, (p.returncode, p.stderr[-600:])
        return p.stdout

    def step(source):
        file.write_text(source)
        return json.loads(call("graph", file.name))["nodes"][0]["steps"][0]

    assert step(sample)["model"] == "mock-v1"
    override = sample.replace('run "Executor"', 'run "Executor"\n    effort "medium"\n    model "mock-v2"')
    assert step(override)["effort"] == "medium"
    other = step(sample.replace('run "Executor"', 'run "Executor"\n    profile "other"'))
    assert other["profile"] == "other" and "model" not in other and "effort" not in other
    for bad in [sample.replace('"low"', '"fast"'), sample.replace('model "mock-v1"', 'model "bad id"'),
                sample.replace('profile "anthropic-opus"', ''), override.replace('"medium"', '"wrong"')]:
        file.write_text(bad)
        call("check", file.name, expected=1)
    if os.name == "nt":
        sys.exit(0)
    with HTTPServer(("127.0.0.1", 0), Provider) as server:
        profile = root / ".bboxy450-harness/profiles/anthropic-opus.md"
        profile.parent.mkdir(parents=True)
        config = f"""---
name: Private test
provider: anthropic
model: wrong-default
endpoint: http://127.0.0.1:{server.server_port}
api_key: fixture
---
"""
        profile.write_text(config)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            command = [sys.executable, "-I", str(Path(__file__).resolve()), "agent"]
            profile.with_name("critic.md").write_text(
                f"---\nname: Critic\nprovider: acp-agent\nagent:\n  command: {json.dumps(command)}\n---\n")
            file.write_text(override.rstrip()[:-1] + """  step Critic {
    run "Architect"
    profile "critic"
    needs "Ping.reply"
    gives "review"
    check "Confirm receipt."
  }
}
""")
            rows = [json.loads(line)["event"] for line in call(file.name, "--json").splitlines()]
            answers = [e["body"]["markdown"] for e in rows if e["type"] == "item_completed"
                       and e.get("body", {}).get("kind") == "agent_message"]
            assert answers == ["EDEN_OK", "ACP_OK"], answers
            print("Mixed direct and ACP replies", answers)
            assert seen == [("/v1/messages", True, "mock-v2", {"effort": "medium"})], seen
            assert profile.read_text() == config
            print("Direct Anthropic request", seen, "profile unchanged")
            org = Path(__file__).with_name("Observatory.den").read_text()
            org = org.replace('role "Architect"', 'role "Architect"\n      profile "anthropic-opus"')
            org = org.replace('role "Executor"', 'role "Executor"\n      profile "critic"')
            def graph(text):
                file.write_text(text)
                return json.loads(call("graph", file.name))["nodes"][0]["steps"]

            source, sink = graph(org)
            assert source["org"] == "Observatory" and source["seat"] == sink["seat"] == "Ash"
            assert source["swarm"] == "Field" and sink["swarm"] == "Review"
            assert sink["needs"] == ["Measure.decision"] and sink["run"] == "Executor"
            assert graph(org.replace('run "Review.Ash"', 'run "Review.Ash"\n    profile "local"'))[1]["profile"] == "local"
            for old,new in [
                ('Review.Ash', 'Field.June'), ('swarm Review', 'swarm Field'),
                ('role "Executor"', 'role "Admin"'), ('character "A skeptical', 'unknown "A skeptical'),
                ('role "Executor"', 'role "Executor"\n      role "Oracle"'),
                ('recipe Gauge', 'invalid Gauge'), ('Measure.decision', 'Challenge.review'),
                ('Measure.decision', 'Measure.missing'), ('gives "decision"', 'gives "decision", "other"'),
                ('swarm Review {','swarm Review {\n    seat Ash {\n      role "Executor"\n      character "duplicate"\n    }'),
            ]:
                file.write_text(org.replace(old,new))
                call("check",file.name,expected=1)
            watch = '  event Bell {\n    source "a bell"\n    fields "name"\n  }\n  subscribe Listen {\n    on "Bell"\n    trigger "Measure"\n  }\n'
            watched = org.replace("  step Measure",watch+"  step Measure")
            assert graph(watched)[1]["feed_from"] == "Measure.decision"
            file.write_text(watched.replace('trigger "Measure"', 'trigger "Challenge"'))
            call("check", file.name, expected=1)
            file.write_text(org.replace('Review.Ash','Review.Missing'))
            assert not call(file.name,"--json",expected=2) and len(seen)==1
            file.write_text(org)
            trace = root / "received.json"
            trace.unlink(missing_ok=True)
            call(file.name,"--json",expected=2)  # EDEN_OK is not a Den record
            assert not trace.exists() and len(seen)==2
            server.answer = 'module results.Alert\nrecipe Alert {\n title "Alert"\n body "Gauge above threshold."\n}'
            result = [json.loads(line) for line in call(file.name,"--json").splitlines()]
            assert [r["event"]["type"] for r in result].count("session_closed")==2
            assert len(seen)==3
            direct = prompts[-1]
            acp = trace.read_text()
            for expected in ["Field", "field hydrologist", "Bridge gauge", "Role Architect"]:
                assert expected in direct, expected
            for expected in ["Review", "skeptical dispatcher", "Gauge above threshold.", "Role Executor"]:
                assert expected in acp, expected
            assert "skeptical dispatcher" not in direct and "field hydrologist" not in acp and "Bridge gauge" not in acp
            print("Observatory: 11 invalid graphs rejected, malformed handoff stopped, direct → ACP, two distinct Ash prompts verified")
        finally:
            server.shutdown()

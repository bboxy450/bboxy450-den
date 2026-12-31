# Electric Den https://github.com/bboxy450/bboxy450-den
# Keep credit attached https://github.com/bboxy450/bboxy450-den/blob/main/ATTRIBUTION.md
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

exe = Path(sys.argv[1]).resolve()
example = Path(__file__).with_name("Observatory.den")
with tempfile.TemporaryDirectory(dir="/tmp") as home:
    root = Path(home)
    env = dict(os.environ, HOME=home, USERPROFILE=home)
    start = root / "start.den"
    start.write_bytes(example.read_bytes())
    answer = 'module reports.Rain\nrecipe Rain {\n title "Above threshold"\n body "2.1 m"\n}'
    fixture = root / "answer.sse"
    parts = [{"delta": {"content": answer}, "finish_reason": None}, {"delta": {}, "finish_reason": "stop"}]
    fixture.write_text("".join("data: "+json.dumps({"choices": [{"index": 0, **p}]})+"\n\n"
                               for p in parts)+"data: [DONE]\n\n")

    def call(*args, ok=True):
        p = subprocess.run([exe, start.name, *args], cwd=root, env=env,
                           capture_output=True, text=True, timeout=30)
        assert (p.returncode == 0) == ok, (p.returncode, p.stderr[-450:])
        if not ok:
            assert not p.stdout, p.stdout[:200]
        return p.stdout

    original = call("--scripted", fixture.name)
    run, = (root / ".bboxy/runs").iterdir()
    fixture.unlink()
    args = ("--replay", run.name)
    def tree():
        return {f: f.read_bytes() for f in root.rglob("*") if f.is_file()}
    before = tree()
    assert call(*args) == original == (answer + "\n") * 2
    replay = call(*args, "--json")
    assert call(*args, "--json") == replay and tree() == before
    graph = json.loads(replay)["graph"]
    a, b = graph["nodes"]
    assert b["feed_from"] == a["name"] and b["parents"] == [[a["name"], a["result"]]]
    assert b["state"] != a["state"]
    call(*args, "--profile", "missing", ok=False)
    for f in [start, run/"start.den", run/"tasks"/(a["name"]+".den"),
              run/"outputs"/(b["name"]+".den"),run/"compiled.den"]:
        f.write_bytes(before[f].replace(b"Ash", b"Sky") if b"Ash" in before[f] else b"invalid")
        call(*args, ok=False)
        f.write_bytes(before[f])
    (run/"compiled.den").unlink()
    call(*args, ok=False)
    print("Replay identical twice without provider, no new writes, parent digest propagated, damaged and incomplete snapshots refused")

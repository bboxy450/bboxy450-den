# Electric Den https://github.com/bboxy450/bboxy450-den
# Keep credit attached https://github.com/bboxy450/bboxy450-den/blob/main/ATTRIBUTION.md
import hashlib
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
    def script(answer):
        parts = [{"delta": {"content": answer}, "finish_reason": None}, {"delta": {}, "finish_reason": "stop"}]
        fixture.write_text("".join("data: "+json.dumps({"choices": [{"index": 0, **p}]})+"\n\n"
                                   for p in parts)+"data: [DONE]\n\n")

    script(answer)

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
    def inspect_run(*options):
        return json.loads(call(*args, *options, "--json"))

    first, last = inspect_run("--artifacts")
    assert first["node"] == a["name"] == first["name"] and first["kind"] == "answer"
    assert last["parents"] == b["parents"] and "answer" not in last
    parent, identity = last["parents"][0]
    item = inspect_run("--artifact", parent)
    assert item["result"] == identity and item["answer"] == answer
    assert parent in call(*args, "--artifacts") and answer in call(*args, "--artifact", parent)
    call(*args, "--artifact", "Absent", ok=False)
    call(*args, "--check-file", parent, ok=False)
    call("--artifacts", ok=False)
    assert tree() == before
    call(*args, "--profile", "missing", ok=False)
    for f in [start, run/"start.den", run/"tasks"/(a["name"]+".den"),
              run/"outputs"/(b["name"]+".den"),run/"compiled.den"]:
        f.write_bytes(before[f].replace(b"Ash", b"Sky") if b"Ash" in before[f] else b"invalid")
        call(*args, ok=False)
        call(*args, "--artifacts", ok=False)
        call(*args, "--artifact", parent, ok=False)
        call(*args, "--check-file", parent, ok=False)
        f.write_bytes(before[f])
    (run/"compiled.den").unlink()
    call(*args, ok=False)
    print("Replay identical twice without provider, no new writes, parent digest propagated, damaged and incomplete snapshots refused")

    readings = root / "data"
    readings.mkdir()
    path = readings / "gauge"
    path.write_bytes(b"2.1 m\x00\xff")
    digest = hashlib.sha256(path.read_bytes()).hexdigest()

    def describe(locator, kind="file", sha=digest):
        previous = set(run.parent.iterdir())
        digest_field = f'digest "{sha}"' if sha is not None else ""
        script(f"""module reports.Rain
recipe Rain {{
 title "Above threshold"
 kind "{kind}"
 locator "{locator}"
 {digest_field}
 operations "read, touch MARKER"
 body "2.1 m"
}}""")
        call("--scripted", fixture.name)
        fixture.unlink()
        new, = set(run.parent.iterdir()) - previous
        return "--replay", new.name

    args = describe("data/gauge")
    before = tree()
    item = inspect_run("--artifact", parent)
    assert item["name"] == "Rain" and item["locator"] == "data/gauge"
    assert item["digest"] == digest and "touch MARKER" in item["operations"]
    check = ("--check-file", parent)
    assert inspect_run(*check)["status"] == "matching" and tree() == before
    receipt = run.parent / args[1] / "outputs" / (last["node"] + ".den")
    receipt.write_bytes(before[receipt].replace(b"2.1 m", b"9.9 m"))
    call(*args, *check, ok=False)
    receipt.write_bytes(before[receipt])
    path.write_text("secret-content")
    assert inspect_run(*check)["status"] == "changed"
    assert "secret-content" not in call(*args, *check)
    path.unlink()
    assert inspect_run(*check)["status"] == "missing"
    os.mkfifo(path)
    call(*args, *check, ok=False)
    path.unlink()
    path.symlink_to(start)
    call(*args, *check, ok=False)
    path.unlink()
    path.mkdir()
    call(*args, *check, ok=False)
    path.rmdir()
    readings.rmdir()
    readings.symlink_to(root)
    call(*args, *check, ok=False)
    readings.unlink()
    for locator in ("../start.den", str(start), ".bboxy"):
        call(*describe(locator), *check, ok=False)
    args = describe("start.den", sha=None)
    assert "digest" not in inspect_run("--artifact", parent)
    call(*args, *check, ok=False)
    args = describe("proposal-7", "decision", sha=None)
    assert inspect_run("--artifact", parent)["kind"] == "decision"
    call(*args, *check, ok=False)
    args = describe("https://user:SECRET@example.org/?token=SECRET", "remote")
    for opts in [("--artifacts",), ("--artifact", parent)]:
        assert "SECRET" not in call(*args, *opts)
    call(*args, *check, ok=False)
    assert not (root / "MARKER").exists()
    print("Followed parent offline, checked matching/changed/missing files, refused unsafe paths and opaque handles")

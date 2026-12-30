# Electric Den https://github.com/bboxy450/bboxy450-den
# Keep credit attached https://github.com/bboxy450/bboxy450-den/blob/main/ATTRIBUTION.md
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

exe = Path(sys.argv[1]).resolve()
sample = Path(__file__).with_name("Releases.den").read_text()
with tempfile.TemporaryDirectory(dir="/tmp" if os.name == "posix" else None) as t:
    root = Path(t)
    env = dict(os.environ, HOME=t, USERPROFILE=t)
    def call(*args, data="", code=0):
        p = subprocess.run([exe, *args], cwd=t, env=env, input=data,
                           capture_output=True, text=True, timeout=20)
        assert p.returncode == code, (args,p.returncode,p.stdout,p.stderr)
        return p.stdout

    book = root/"Releases.den"
    book.write_text(sample)
    call("check", book)
    graph = json.loads(call("graph", book.name))["nodes"][0]
    assert [s["trigger"] for s in graph["subscriptions"]] == ["Review","Note"]
    for before, after in [('on "Published"', 'on "Unknown"'),('trigger "Review"', 'trigger "Unknown"'),
                          ('channel=stable','undeclared=value'),('channel=stable','stable'),
                          ('subscribe Preview','subscribe Stable'),('trigger "Note"', 'trigger "Review"'),
                          ('"tag", "channel"', '"tag", "tag"'),('needs "Review.summary"','needs "Review.summary", "Note.idea"')]:
        book.write_text(sample.replace(before,after,1))
        assert "X360" in call("check",book,code=1)
    print("Compiled two subscriptions and rejected eight invalid graphs")
    if os.name == "nt":
        sys.exit(0)
    book.write_text(sample)
    sse = root/"answer.sse"
    chunks = [{"index":0,"delta":{"content":"Observed."},"finish_reason":None},
              {"index":0,"delta":{},"finish_reason":"stop"}]
    sse.write_text("".join("data: "+json.dumps({"choices":[c]})+"\n\n" for c in chunks)+"data: [DONE]\n\n")
    log = root/"events.jsonl"
    errors = root/"host.log"
    def launch():
        with log.open("w") as out, errors.open("w") as err:
            return subprocess.Popen([exe,book.name,"--json","--scripted",sse],cwd=t,env=env,stdout=out,stderr=err)
    def wait_for(test):
        for _ in range(300):
            assert host.poll() is None,errors.read_text()
            if test():
                return
            time.sleep(.05)
        raise AssertionError(errors.read_text())
    def rpc(code, bad=False):
        req={"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"python_execute","arguments":{"source":code}}}
        r=json.loads(call("mcp",run.name,data=json.dumps(req)+"\n"))["result"]
        assert r["isError"]==bad,r
        return r["content"][0]["text"]
    def emit(identity,channel,code=0):
        return call("emit",run.name,"Published",identity,data=json.dumps({"tag":"v7","channel":channel}),code=code)
    def messages():
        return sorted((root/".bboxy/messages").glob("*.den"))
    def stop():
        (run/"stop.den").write_text('module run.Stop\nrecipe Stop {\n title "Stop"\n body "Drain"\n}\n')
        assert host.wait(timeout=10)==0,errors.read_text()
    host=launch()
    try:
        wait_for(lambda:"Subscriptions ready" in errors.read_text())
        run,=(root/".bboxy/runs").iterdir()
        assert "Stable" in rpc("print(eden.subscriptions)")
        call("emit",run.name,"Published","bad",data='{"tag":"v7"}',code=2)
        rpc('eden.emit("Unknown","bad",{})',True)
        emit("ignored","nightly")
        time.sleep(.35)
        assert not log.stat().st_size and not list(run.glob("tasks/*.den"))
        with ThreadPoolExecutor(max_workers=12) as pool:
            results=list(pool.map(lambda _: emit("vendor/7","stable"),range(12)))
        first=results[0]
        assert results==[first]*12
        assert first==call("emit",run.name,"Published","vendor/7",data='{"channel":"stable","tag":"v7"}')
        assert first==emit("vendor/7","stable")
        emit("vendor/7","preview",2)
        wait_for(lambda:len(messages())>=2)
        rpc('eden.emit("Published","next",{"tag":"v8","channel":"preview"})')
        wait_for(lambda:len(messages())>=3)
        stop()
        emit("late","stable",2)
        rows=[json.loads(line) for line in log.read_text().splitlines()]
        prompts=[r["event"]["body"]["blocks"][0]["text"] for r in rows
                 if r["event"].get("body",{}).get("kind")=="user_message"]
        roles=[v.split("Task Releases_")[1].split("_")[0] for v in prompts]
        assert roles==["Review","Announce","Note"],roles
        assert "vendor/7" in prompts[0] and "vendor/7" in prompts[1] and "v8" in prompts[2]
        assert len(messages())==len(list(run.glob("tasks/*.den")))==len(list(run.glob("events/*.den")))==3
        assert sum(r["event"]["type"]=="session_closed" for r in rows)==3
        print("Ordered roles",roles,"IR events",len(rows),"closed sessions",3)
        print("No early launch, exact filters, duplicate, conflict, Python, CLI and stop passed")
    finally:
        if host.poll() is None:
            host.kill()
            host.wait()

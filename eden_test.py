# Electric Den https://github.com/bboxy450/bboxy450-den
# Keep credit attached https://github.com/bboxy450/bboxy450-den/blob/main/ATTRIBUTION.md
import json, os, subprocess, sys, tempfile, time
from pathlib import Path

exe=Path(sys.argv[1]).resolve()
sample=Path(__file__).with_name("Studio.den").read_text()
with tempfile.TemporaryDirectory(dir="/tmp" if os.name=="posix" else None) as t:
    root=Path(t)
    env={**os.environ,"HOME":t,"USERPROFILE":t}
    def scripted(text):
        parts=[{"index":0,"delta":{"content":text},"finish_reason":None},{"index":0,"delta":{},"finish_reason":"stop"}]
        (root/"reply.sse").write_text("".join("data: "+json.dumps({"choices":[p]})+"\n\n" for p in parts)+"data: [DONE]\n\n")
    def cmd(*args):return [exe,*args,"--json","--scripted","reply.sse"]
    def call(*args,ok=True):
        p=subprocess.run(cmd(*args),cwd=t,env=env,text=True,capture_output=True,timeout=60)
        assert (p.returncode==0)==ok,(p.returncode,p.stderr[-800:])
        return [json.loads(line) for line in p.stdout.splitlines()]
    graph=json.loads(subprocess.check_output([exe,"graph",Path(__file__).with_name("Studio.den").name],cwd=Path(__file__).resolve().parent))
    steps=graph["nodes"][0]["steps"]
    assert steps[0]["prompt"].startswith("Design") and steps[1]["needs"]==["Design.plan"]
    if os.name=="nt":
        for command in ["make a studio","Studio.den","schema"]:
            result=subprocess.run([exe,command],cwd=t,env=env,capture_output=True,text=True,timeout=10)
            assert result.returncode==2 and "WSL" in result.stderr,result
        assert not (root/"start.den").exists() and not (root/".bboxy").exists()
        print("Windows graph and explicit Unix-only launch boundary passed")
        sys.exit(0)
    scripted(sample.replace('run "Executor"','run "BadRole"'))
    assert len({r["session"] for r in call("make a studio",ok=False)})==1
    assert not (root/"start.den").exists()
    scripted(sample)
    rows=call("make a studio")
    assert (root/"start.den").read_text()==sample
    assert not call("no overwrite",ok=False)
    assert len({r["session"] for r in rows})==3
    for sid in {r["session"] for r in rows}:
        events=[r for r in rows if r["session"]==sid]
        assert events[-1]["event"]["type"]=="session_closed"
        assert [r["seq"] for r in events]==sorted({r["seq"] for r in events})
    assert len(list(root.glob(".bboxy/runs/*/tasks/*.den")))==2
    print("Prompt, validation, no clobber, two role sessions and ordered IR passed")
    scripted("OK")
    live=sample.replace(" intent ", ' lifetime "live"\n intent ').replace('  needs "Design.plan"\n','')
    (root/"live.den").write_text(live)
    before=set(root.glob(".bboxy/runs/*"))
    p=subprocess.Popen(cmd("live.den"),cwd=t,env=env,stdout=subprocess.PIPE)
    try:
        assert json.loads(p.stdout.readline())["seq"]==1
        p.stdout.close()
        run,=set(root.glob(".bboxy/runs/*"))-before
        child='module tasks.Child\ntask Child {\n title "Child"\n role Executor\n verify $ e-den check live.den\n brief "Review"\n}\n'
        req={"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"python_execute","arguments":{"source":"eden.dispatch("+repr(child)+")"}}}
        def submit(bad=False):
            result=subprocess.run([exe,"mcp",run.name],cwd=t,env=env,input=json.dumps(req)+"\n",text=True,capture_output=True,check=True,timeout=10)
            assert json.loads(result.stdout)["result"]["isError"]==bad,result.stdout
        args=req["params"]["arguments"]
        original=args["source"]
        args["source"]=original.replace("Child","Studio_Design")
        submit(True)
        args["source"]=original
        submit()
        submit()
        for _ in range(150):
            if len(list(root.glob(".bboxy/messages/*.den")))>=5:break
            time.sleep(.1)
        (run/"stop.den").write_text('module run.Stop\nrecipe Stop {\n title "Stop"\n body "Drain"\n}\n')
        assert p.wait(timeout=15)==0
        assert len(list(run.glob("tasks/*.den")))==3
        assert len(list(root.glob(".bboxy/messages/*.den")))==5
        print("Viewer disconnect, live Python dispatch, duplicate suppression and stop passed")
    finally:
        if p.poll() is None:p.kill();p.wait()

# bboxy450-singularity · https://github.com/bboxy450/bboxy450-singularity
# Credit reuse accurately https://github.com/bboxy450/bboxy450-singularity/blob/main/ATTRIBUTION.md
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

exe = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    env = dict(os.environ, HOME=tmp, USERPROFILE=tmp)
    def call(*args, data=""):
        return subprocess.run([exe, *args], cwd=tmp, input=data, capture_output=True,
                              text=True, check=True, env=env, timeout=20).stdout
    call("init")
    moon = root / ".bboxy/Moon.den"
    assert not (root / ".git").exists()
    assert not (root / ".agents").exists()
    assert "2 states" in call("check", moon)
    source = moon.read_text()
    config = json.loads((moon.parent / "den.mcp.json").read_text())
    assert Path(config["mcpServers"]["den"]["command"]).samefile(exe)
    moon.write_text("mine")
    call("init", "--skill")
    skill = root / ".agents/skills/den/SKILL.md"
    assert "den_render" in skill.read_text()
    skill.write_text("custom")
    call("init", "--skill")
    assert moon.read_text()=="mine" and skill.read_text()=="custom"
    requests = [("initialize",{}),("tools/list",{})]
    for name, text in [("den_check",source),("den_render",source),("den_check","broken")]:
        requests.append(("tools/call",dict(name=name, arguments={"source":text})))
    stream = "".join(json.dumps(dict(jsonrpc="2.0",id=i,method=m,params=p))+"\n"
                     for i,(m,p) in enumerate(requests))
    replies = [json.loads(line)["result"] for line in call("mcp", data=stream).splitlines()]
    assert replies[0]["serverInfo"]["name"] == "bboxy450-den"
    assert {"orient","knowledge_orient","python_execute","den_check","den_render","task_create","message_send"} <= {t["name"] for t in replies[1]["tools"]} and not replies[2]["isError"]
    assert "Moon" in replies[3]["content"][0]["text"] and replies[4]["isError"]
    print("offline init, skill, no overwrites, MCP check/render and rejection passed")

    # No installed Python, browser, credentials or user configuration required.
    env["PATH"] = ""
    for name in (".claude", ".codex", ".gemini", ".cursor"):
        (root/name).mkdir()
    cfg = root/".codex/config.toml"
    cfg.write_text('# keep\nmodel = "test"\n')
    existing = root/".cursor/mcp.json"
    existing.write_text('{"mcpServers":{"other":{"command":"keep"}}}')
    call("install")
    once = cfg.read_bytes()
    call("install")
    assert cfg.read_bytes()==once and b"# keep" in once and once.count(b"[mcp_servers.den]")==1
    for file in (".claude.json",".cursor/mcp.json",".gemini/settings.json"):
        assert Path(json.loads((root/file).read_text())["mcpServers"]["den"]["command"]).samefile(exe)
    assert json.loads(existing.read_text())["mcpServers"]["other"]["command"] == "keep"
    assert skill.read_text()=="custom"
    existing.write_text('{"mcpServers":{"den":{"command":"mine"}}}')
    collision = subprocess.run([exe,"install"], cwd=tmp,env=env,capture_output=True,timeout=10)
    assert collision.returncode and "mine" in existing.read_text()

    def rpc(name, args=None, failed=False):
        payload = dict(jsonrpc="2.0",id=1,method="tools/call",params=dict(name=name,arguments=args or {}))
        reply = json.loads(call("mcp",data=json.dumps(payload)+"\n"))["result"]
        assert reply["isError"] == failed, reply
        if not failed:
            return json.loads(reply["content"][0]["text"])

    assert "python_execute" in rpc("orient")["tools"]
    assert "distill" in rpc("knowledge_orient")["distill"]
    task = dict(name="Beam",title="Beam",brief="Count the lights",verify="true")
    path = rpc("task_create",task)["path"]
    rpc("task_create",task,True)
    assert path in rpc("task_list") and rpc("task_status",dict(path=path))["status"]=="Open"
    assert "Count the lights" in rpc("knowledge_fetch",dict(path=path))["source"]
    rpc("knowledge_fetch",dict(path="../outside.den"),True)
    rpc("knowledge_write",dict(path="notes/Example.den",source=source))
    rpc("knowledge_write",dict(path="notes/Example.den",source=source),True)
    result=rpc("python_execute",dict(source='print(len(records))\nsum(range(10))',paths=[path]))
    assert result=={"result":"45","stdout":"1\n"},result
    rpc("python_execute",dict(source="1/0"),True)
    rpc("python_execute",dict(source="open('/etc/passwd').read()"),True)
    import concurrent.futures
    with subprocess.Popen([exe,"mcp"],cwd=tmp,env=env,text=True,stdin=subprocess.PIPE,stdout=subprocess.PIPE) as client:
        def send(method):
            client.stdin.write(json.dumps(dict(jsonrpc="2.0",id=2,method=method,params=dict(uri="den://project/inbox")))+"\n")
            client.stdin.flush()
        with concurrent.futures.ThreadPoolExecutor(1) as reader:
            def receive():
                return json.loads(reader.submit(client.stdout.readline).result(6))
            try:
                send("resources/subscribe")
                assert receive()["result"]=={}
                rpc("message_send",dict(text="Lights on"))
                assert receive()["method"]=="notifications/resources/updated"
                send("resources/read")
                assert "Lights on" in receive()["result"]["contents"][0]["text"]
                send("resources/unsubscribe")
                assert receive()["result"]=={}
            finally:
                client.stdin.close()
                try:
                    client.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    client.kill()
    print("Four clients, config conflict, inline Python, project records, tasks and cross-process inbox passed")

# Adapted from bboxy450-singularity https://github.com/bboxy450/bboxy450-singularity/blob/93db52c77be2383172ad9d827a6f8f25f779bd47/scripts/formal.py
# Credit reuse accurately https://github.com/bboxy450/bboxy450-den/blob/main/ATTRIBUTION.md
from pathlib import Path
import hashlib, json, platform, re, subprocess, tarfile, tempfile, tomllib

ROOT = Path(__file__).resolve().parents[1]

def artifact(pin, path):
    """Download only a pinned public artifact, with bounded IO and atomic install."""
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(prefix="download-", dir=path.parent) as own:
            staged = Path(own) / "artifact"
            subprocess.run(["curl", "-fsSL", "--retry", "2", "--max-time", "180",
                            "-o", str(staged), pin["url"]], check=True, timeout=560)
            verify_digest(staged, pin["sha256"])
            staged.replace(path)
    verify_digest(path, pin["sha256"])
    return path

def verify_digest(path, expected):
    actual = hashlib.sha256(path.read_bytes()).hexdigest()
    if actual != expected:
        raise ValueError(f"artifact checksum mismatch: {path}: {actual} != {expected}")

def tools(target):
    pins = json.loads((ROOT / "verification/tools.lock.json").read_text())
    cache = target / "tools"
    jar = artifact(pins["tlc"], cache / "tla2tools.jar")
    host = f"{platform.system()}-{platform.machine()}"
    if host not in pins["java"]:
        raise ValueError(f"no pinned unattended Java runtime for {host}; add a reviewed tools.lock.json entry")
    pin = pins["java"][host]
    archive = artifact(pin, cache / f"java-{host}.tar.gz")
    runtime = cache / f"java-{host}-{pin['version']}"
    if not runtime.exists():
        with tempfile.TemporaryDirectory(prefix="extract-", dir=cache) as own:
            with tarfile.open(archive) as tar:
                tar.extractall(own, filter="data")
            entries = list(Path(own).iterdir())
            if len(entries) != 1:
                raise ValueError("unexpected Java archive layout")
            entries[0].replace(runtime)
    java = runtime / ("Contents/Home/bin/java" if platform.system() == "Darwin" else "bin/java")
    if not java.is_file():
        raise ValueError(f"Java runtime missing executable: {java}")
    return java, jar, pins

def dot_graph(path, width):
    """Normalize TLC's labeled DOT graph to exact integer states and edge pairs."""
    nodes = {}
    edges = []
    for line in path.read_text().splitlines():
        edge = re.match(r'\s*(-?\d+)\s*->\s*(-?\d+)\s*\[label="A(\d+)"', line)
        if edge:
            edges.append(tuple(edge.groups()))
            continue
        node = re.match(r'\s*(-?\d+)\s*\[label="((?:\\.|[^"\\])*)"', line)
        if node:
            values = {int(i): int(v) for i, v in re.findall(r'v(\d+) = (-?\d+)', node[2])}
            if set(values) != set(range(width)):
                raise ValueError(f"unrecognized TLC state: {node[2]}")
            nodes[node[1]] = tuple(values[i] for i in range(width))
    if not nodes:
        raise ValueError(f"TLC did not emit states: {path}")
    transitions = {(nodes[a], int(action), nodes[b]) for a, b, action in edges}
    return set(nodes.values()), transitions

def native_graph(root, name):
    states = {tuple(map(int, line.split(','))) for line in (root / f"{name}.states").read_text().splitlines()}
    edges = set()
    for line in (root / f"{name}.edges").read_text().splitlines():
        if not line:
            continue
        a, action, b = line.split('\t')
        edges.add((tuple(json.loads(a)), int(action), tuple(json.loads(b))))
    return states, edges

class TlcTimeout(ValueError):
    """One TLC process exceeded its limit. In the pool that may be contention."""

def tlc(java, jar, root, name, graph):
    suffix = "Graph" if graph else ""
    command = [str(java), "-XX:ActiveProcessorCount=2", "-Xmx256m", "-XX:+UseSerialGC", "-cp", str(jar),
               "tlc2.TLC", "-workers", "1", "-lncheck", "final", "-cleanup", "-config", f"{name}{suffix}.cfg",
               "-metadir", str(root / f"{name}{suffix}-metadata")]
    if graph:
        command += ["-dump", "dot,actionlabels", f"{name}.dot"]
    command += [name]
    try:
        # TLC extracts standard modules using java.io.tmpdir and deletes them
        # on exit. Concurrent checking slots must never own the same files.
        with tempfile.TemporaryDirectory(prefix="tlc-", dir=root) as own:
            command.insert(1, f"-Djava.io.tmpdir={own}")
            result = subprocess.run(command, cwd=root, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                    text=True, timeout=60)
    except subprocess.TimeoutExpired as error:
        output = error.stdout or b""
        (root / f"{name}{suffix}.log").write_bytes(output if isinstance(output, bytes) else output.encode())
        raise TlcTimeout(f"TLC timed out: {name}; incomplete is not a pass") from error
    (root / f"{name}{suffix}.log").write_text(result.stdout)
    return result

def verdict(result):
    output = result.stdout
    if result.returncode == 0 and "Model checking completed. No error has been found." in output:
        return "pass"
    # Exit status and named diagnostics must agree; syntax/tool errors are never expected negatives.
    for name, code, diagnostic in [("safety", 12, "is violated"), ("deadlock", 11, "Deadlock reached"),
                                   ("liveness", 13, "Temporal properties were violated")]:
        if result.returncode == code and diagnostic in output:
            return name
    raise ValueError(f"TLC tool failure (exit {result.returncode}):\n{output[-4000:]}")

root = ROOT / "target/formal"
contract = tomllib.loads((ROOT / "verification/contracts.toml").read_text())
assert contract["package"] == tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["name"]
assert all((ROOT / p).is_file() for p in contract["sources"])
java, jar, _ = tools(ROOT / "target")
rows = (root / "manifest.tsv").read_text().splitlines()
assert [row.split()[:2] for row in rows] == [["DenInbox","pass"], ["BrokenDenInbox","safety"], ["Dispatch","pass"], ["BrokenDispatch","safety"], ["Handoff","pass"], ["BrokenHandoff","safety"], ["Snapshot","pass"], ["BrokenSnapshot","safety"], ["Subscription","pass"], ["BrokenSubscription","safety"]]
for row in rows:
    name, expected, count, width = row.split()
    if verdict(tlc(java, jar, root, name, True)) != "pass":
        raise ValueError(name)
    graph = dot_graph(root / f"{name}.dot", int(width))
    if graph != native_graph(root, name) or len(graph[0]) != int(count):
        raise ValueError(f"{name} graph mismatch")
    if verdict(tlc(java, jar, root, name, False)) != expected:
        raise ValueError(f"{name} verdict mismatch")
    print(name, expected, len(graph[0]), "states", len(graph[1]), "edges match")

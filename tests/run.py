#!/usr/bin/env python3
"""Runs tests/app.test.ts off the screen: the real app, the real tunnel client, and a stand-in for
OpenAI's tunnel service, with folders and a Keychain item of its own, away from the tunnels and
settings of whoever runs it.

    tests/run.py [--keep] [arguments for `nsh test`]

The test prints `do: <what>` where the world around the app should change, and this does it.
"""
import json, os, re, shutil, subprocess, sys, tempfile, time, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
SERVICE, SERVER = 8791, 8792
ROOT = "/tmp/tunnelhand-test"
KEYCHAIN = "Tunnelhand (test)"

only = os.environ.get("ONLY")
keep = "--keep" in sys.argv
box = tempfile.mkdtemp(prefix="tunnelhand.", dir="/tmp")
env = {**os.environ,
       "TUNNEL_CLIENT_STATE_DIR": f"{box}/state", "XDG_CONFIG_HOME": f"{box}/config",
       "TUNNELHAND_DATA": f"{box}/data", "CONTROL_PLANE_BASE_URL": f"http://127.0.0.1:{SERVICE}",
       # What someone may have in their shell must not decide which tunnel connects.
       "CONTROL_PLANE_TUNNEL_ID": "tunnel_" + "f" * 32, "CONTROL_PLANE_API_KEY": "sk-from-the-shell"}
for name in ["state", "config", "data"]:
    os.makedirs(f"{box}/{name}")
shutil.rmtree(ROOT, ignore_errors=True)
os.makedirs(ROOT)
# A path that the test can know.
os.symlink(f"{HERE}/mcp_server.py", f"{ROOT}/mcp_server.py")
running, wrong = {}, []


def start(name, *arguments):
    running[name] = subprocess.Popen([sys.executable, *arguments], env=env, cwd=HERE)


def ctl(ask=""):
    with urllib.request.urlopen(f"http://127.0.0.1:{SERVICE}/ctl?{ask}") as answer:
        return json.load(answer)


def forget():
    subprocess.run(["security", "delete-generic-password", "-s", KEYCHAIN], capture_output=True)


def clients():
    """The tunnel clients that run for this test."""
    listed = subprocess.run(["ps", "-axo", "pid=,command="], capture_output=True, text=True).stdout
    return [line for line in listed.splitlines() if box in line and "tunnel-client" in line and " run " in line]


def stop_clients():
    for line in clients():
        subprocess.run(["kill", line.split()[0]])


def check(ok, words):
    print(f"   {'ok ' if ok else 'BAD'} {words}", flush=True)
    if not ok:
        wrong.append(words)


def do(what):
    verb, _, rest = what.partition(" ")
    if verb == "service":
        if rest == "up":
            start("service", "control_plane.py", str(SERVICE))
        else:
            running.pop("service").kill()
    elif verb == "server":
        if rest == "up":
            start("server", "mcp_server.py", str(SERVER))
        else:
            running.pop("server").kill()
    elif verb == "ctl":
        ctl(rest)
    elif verb == "clients":
        found = clients()
        check(len(found) == int(rest), f"{len(found)} tunnel clients run, {rest} expected")
    elif verb == "secrets":
        text = "".join(open(os.path.join(at, f), errors="ignore").read()
                       for at, _, files in os.walk(box) for f in files if not f.endswith(".sock"))
        check(not re.search(r"sk-(good|other)|hidden-value", text), "no secret is in a file")
    elif verb == "alone":
        most = {k: v["most"] for k, v in ctl()["tunnels"].items()}
        check("tunnel_" + "f" * 32 not in most, "the shell's tunnel ID was not used")
        print("  ", most)
    elif verb == "add-elsewhere":
        """A tunnel set up by hand, before the app."""
        subprocess.run(["tunnel-client", "runtimes", "connect", "--alias", "by-hand", "--tunnel-id",
                        "tunnel_" + "e" * 32, "--mcp-command", f"python3 {HERE}/mcp_server.py",
                        "--runtime-api-key", "env:BY_HAND"],
                       env={k: v for k, v in env.items() if not k.startswith("CONTROL_PLANE_") or k.endswith("URL")}
                       | {"BY_HAND": "sk-good-key-1234"}, capture_output=True)
    elif verb == "fresh":
        # Another build of the app has to make the item itself, or macOS asks before it may read it.
        forget()
        stop_clients()
        for name in ["state", "data"]:
            shutil.rmtree(f"{box}/{name}")
            os.makedirs(f"{box}/{name}")
    else:
        sys.exit(f"unknown: {what}")


forget()
start("service", "control_plane.py", str(SERVICE))
start("server", "mcp_server.py", str(SERVER))
time.sleep(0.5)
code = 1
try:
    given = [a for a in sys.argv[1:] if a != "--keep"]
    code = 0
    for file, host in [("app", ["--target", "macos", "--headless"]), ("away", [])]:
        if only and file != only:
            continue
        # Nothing of the file before.
        stop_clients()
        for name in ["state", "config", "data"]:
            shutil.rmtree(f"{box}/{name}")
            os.makedirs(f"{box}/{name}")
        test = subprocess.Popen(["nsh", "test", *host, *given, f"tests/{file}.test.ts"],
                                cwd=os.path.dirname(HERE), env=env, text=True,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        for line in test.stdout:
            print(line, end="", flush=True)
            if line.startswith("do: "):
                do(line[4:].strip())
        code |= test.wait()
finally:
    stop_clients()
    for process in running.values():
        process.kill()
    forget()
    print(f"kept {box}" if keep else "", end="")
    if not keep:
        shutil.rmtree(box, ignore_errors=True)
for words in wrong:
    print("BAD", words)
sys.exit(code or bool(wrong))

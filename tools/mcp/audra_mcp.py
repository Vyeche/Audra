#!/usr/bin/env python3
"""Audra's control socket as MCP tools, and as a command line.

Audra listens on $XDG_RUNTIME_DIR/audra-control.sock when started with
`--control` (crates/app/src/control.rs). This script speaks to it.

As an MCP server (stdio, JSON-RPC 2.0; no packages needed):
    python3 -I tools/mcp/audra_mcp.py
Tools: audra_keys, audra_press, audra_view, audra_state, audra_screenshot,
audra_clap, audra_cat, audra_cat_state (the screenshot comes back as an
image, so the session sees the window), and audra_cat_capture, which needs
no running Audra: it draws the simulation off-screen (--screenshot, never a
window) with the helper cat set to a pose, and returns the picture.

As a command line, for a quick check:
    python3 -I tools/mcp/audra_mcp.py keys
    python3 -I tools/mcp/audra_mcp.py press MONO
    python3 -I tools/mcp/audra_mcp.py view mixer
    python3 -I tools/mcp/audra_mcp.py state
    python3 -I tools/mcp/audra_mcp.py clap
    python3 -I tools/mcp/audra_mcp.py screenshot /abs/path.png
    python3 -I tools/mcp/audra_mcp.py cat [pet|menu|tip|jump|...]
    python3 -I tools/mcp/audra_mcp.py cat-capture mood=angry kind=girl OUT.png
"""
import base64
import json
import os
import socket
import subprocess
import sys
import tempfile

# The repository, for the capture tool's binary and settings.
REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))

# The real Audra by default; AUDRA_CONTROL_SOCKET points elsewhere, e.g. the
# simulation's audra-mock-control.sock.
# The same place Audra binds it (control::socket_path): the runtime folder,
# else the user's own private folder in the temp folder, never the shared
# temp folder itself, where another user could plant a socket.
_RUNTIME = os.environ.get("XDG_RUNTIME_DIR") or os.path.join(tempfile.gettempdir(), f"audra-{os.getuid()}")
SOCKET = os.environ.get("AUDRA_CONTROL_SOCKET") or os.path.join(_RUNTIME, "audra-control.sock")


def ask(cmd: dict, timeout: float = 10.0) -> dict:
    """Sends one request and returns Audra's reply."""
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.settimeout(timeout)
        try:
            s.connect(SOCKET)
        except OSError as e:
            return {"ok": False, "error": f"Audra isn't listening on {SOCKET} ({e}); start it with --control"}
        s.sendall((json.dumps(cmd) + "\n").encode())
        buf = b""
        while not buf.endswith(b"\n"):
            chunk = s.recv(65536)
            if not chunk:
                break
            buf += chunk
    return json.loads(buf.decode() or '{"ok": false, "error": "no reply"}')


TOOLS = [
    {
        "name": "audra_keys",
        "description": "List Audra's Control Room keys (Dim, Mono, Talkback...) with whether each is lit and can be pressed.",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "audra_press",
        "description": "Press one of Audra's Control Room keys, as a click would. Changes what the unit plays.",
        "inputSchema": {"type": "object", "properties": {"key": {"type": "string", "description": "e.g. MONO, DIM"}}, "required": ["key"]},
    },
    {
        "name": "audra_view",
        "description": "Switch Audra's view.",
        "inputSchema": {"type": "object", "properties": {"to": {"type": "string", "enum": ["mixer", "matrix", "quick"]}}, "required": ["to"]},
    },
    {
        "name": "audra_state",
        "description": "Read Audra's state: the view, the mix being edited, the Control Room switches, Mono on the device, the notice showing.",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "audra_clap",
        "description": "Play one clap through Audra's Reverb and Echo (the page's \"Hear a clap\"), to check the FX path end to end. Needs an effect on.",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "audra_snapshot",
        "description": "Recall one of Audra's stored snapshots (1-8), as a click on its key would. Changes what the unit plays; switches Reverb and Echo as the snapshot keeps them. Refused when it would link IN1/IN2 with 48V on IN1 only, or PAD or mute on IN2 only, or while a 48V press waits: a person does that in Audra.",
        "inputSchema": {"type": "object", "properties": {"n": {"type": "integer", "minimum": 1, "maximum": 8}}, "required": ["n"]},
    },
    {
        "name": "audra_fx",
        "description": "Switch Audra's Reverb or Echo on or off, as its key on the Reverb & Echo page would.",
        "inputSchema": {"type": "object", "properties": {"unit": {"type": "string", "enum": ["reverb", "echo"]}, "on": {"type": "boolean"}}, "required": ["unit", "on"]},
    },
    {
        "name": "audra_strip",
        "description": "One channel's split, fader and pan in the running Audra, as its controls would: strip PB1 / IN3 (1-based); action split, join, fader (db, never above 0), pan (-100..100), pan_reset (the knob's double-click); out = output pair (0 = Main 1/2). Joining IN1/IN2 is refused when it would switch 48V on, PAD off or the mute off on AN2, or while a 48V press waits: a person does that in Audra. Changes what the unit plays.",
        "inputSchema": {"type": "object", "properties": {"strip": {"type": "string"}, "action": {"type": "string", "enum": ["split", "join", "fader", "pan", "pan_reset"]}, "db": {"type": "number"}, "pan": {"type": "integer", "minimum": -100, "maximum": 100}, "out": {"type": "integer", "minimum": 0}}, "required": ["strip", "action"]},
    },
    {
        "name": "audra_input",
        "description": "A mic or instrument input's EQ and AutoSet in the running Audra, as their controls would: strip IN1 (AN1); action read (gain, EQ, AutoSet, Record with EQ), eq (on), band (band 1-3, db -20..0, cuts only, and/or hz), low_cut (hz, 0 = off), autoset (on). Switching the EQ on or moving a band is refused while a band boosts, unless allow_boost. Changes what the unit does.",
        "inputSchema": {"type": "object", "properties": {"strip": {"type": "string"}, "action": {"type": "string", "enum": ["read", "eq", "band", "low_cut", "autoset"]}, "on": {"type": "boolean"}, "band": {"type": "integer", "minimum": 1, "maximum": 3}, "db": {"type": "number", "minimum": -20, "maximum": 0}, "hz": {"type": "integer", "minimum": 0}, "allow_boost": {"type": "boolean"}}, "required": ["strip", "action"]},
    },
    {
        "name": "audra_record_eq",
        "description": "The Babyface's \"Record with EQ\" switch: whether recordings carry the input's EQ.",
        "inputSchema": {"type": "object", "properties": {"on": {"type": "boolean"}, "allow_boost": {"type": "boolean"}}, "required": ["on"]},
    },
    {
        "name": "audra_rec",
        "description": "Rec in Audra's top bar: start or stop a take, or read; the reply names the file.",
        "inputSchema": {"type": "object", "properties": {"action": {"type": "string", "enum": ["start", "stop", "read"]}}, "required": ["action"]},
    },
    {
        "name": "audra_screenshot",
        "description": "Take a picture of Audra's window as it is now; returns the image.",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "audra_cat",
        "description": "Interact with the helper cat in the running Audra, as the pointer or its menu would: pet (a click), menu (a right-click), close, talk, tip, badges, nap, wake, stay, wander, hide, show, boy, girl, neither, jump (to another spot now). Returns the cat's state after.",
        "inputSchema": {"type": "object", "properties": {"action": {"type": "string", "enum": ["pet", "menu", "close", "talk", "tip", "badges", "nap", "wake", "stay", "wander", "hide", "show", "boy", "girl", "neither", "jump"]}}, "required": ["action"]},
    },
    {
        "name": "audra_cat_state",
        "description": "Read the helper cat's state in the running Audra: its spot and the spots on the page, its size, mood, act, whether it's walking, jumping, pointing, napping or staying, its menu, what it's saying.",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "audra_cat_capture",
        "description": "Picture the helper cat in a pose without any running Audra: draws the simulation off-screen (never a window, never sound) and returns the image, plus where the cat may sit. Every field is optional.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "view": {"type": "string", "enum": ["mixer", "matrix", "quick"]},
                "size": {"type": "string", "description": "window size, e.g. 1264x745"},
                "settings": {"type": "string", "description": "a settings folder in target/capture-cfg: dark (default), light, dark-out / light-out (the Mixer's outputs row open), dark-big, z125, z150 (zoom)..."},
                "bin": {"type": "string", "description": "the app to draw with, relative to the repository (default target/release/audra), e.g. a reviewer's own copy"},
                "look": {"type": "string", "description": "where its eyes look: 'x,y'"},
                "at": {"type": "string", "description": "pin the cat's feet: 'x,y' (sitting) or 'x,y,1' (walking)"},
                "clock": {"type": "number", "description": "seconds on its clock (walk step, blinks)"},
                "mood": {"type": "string", "enum": ["easy", "rest", "doze", "rub", "aww", "tilt", "angry", "onair", "mic", "worried", "cheer", "flinch", "nod"]},
                "act": {"type": "string", "description": "stretch|groom|look|loaf, optionally ',seconds' in"},
                "kind": {"type": "string", "enum": ["boy", "girl", "neither"]},
                "pet": {"type": "number", "description": "seconds since a pet (the heart)"},
                "menu": {"type": "boolean", "description": "its right-click menu open (needs 'at')"},
                "say": {"type": "string", "description": "words in its bubble"},
                "point": {"type": "string", "description": "pointing at a spot: 'x,y,seconds'"},
                "leap": {"type": "string", "description": "a jump frame: 'x0,y0,x1,y1,seconds'"},
                "claw": {"type": "boolean", "description": "scratching the panel's edge"},
            },
        },
    },
]


def call(name: str, args: dict) -> list:
    """Runs a tool and returns MCP content blocks."""
    if name == "audra_keys":
        reply = ask({"cmd": "keys"})
    elif name == "audra_press":
        reply = ask({"cmd": "press", "key": args.get("key", "")})
    elif name == "audra_view":
        reply = ask({"cmd": "view", "to": args.get("to", "")})
    elif name == "audra_state":
        reply = ask({"cmd": "state"})
    elif name == "audra_clap":
        reply = ask({"cmd": "clap"})
    elif name == "audra_snapshot":
        reply = ask({"cmd": "snapshot", "n": args.get("n", 0)})
    elif name == "audra_fx":
        reply = ask({"cmd": "fx", "unit": args.get("unit", ""), "on": bool(args.get("on"))})
    elif name == "audra_strip":
        cmd = {"cmd": "strip", "strip": args.get("strip", ""), "action": args.get("action", "")}
        for k in ("db", "pan", "out"):
            if k in args:
                cmd[k] = args[k]
        reply = ask(cmd)
    elif name == "audra_input":
        cmd = {"cmd": "input", "strip": args.get("strip", ""), "action": args.get("action", "")}
        for k in ("on", "band", "db", "hz", "allow_boost"):
            if k in args:
                cmd[k] = args[k]
        reply = ask(cmd)
    elif name == "audra_record_eq":
        # Passed as given: a missing or odd value is refused by Audra, never
        # read as off (both reviewers).
        reply = ask({"cmd": "record_eq", "on": args.get("on"), "allow_boost": args.get("allow_boost", False)})
    elif name == "audra_rec":
        reply = ask({"cmd": "rec", "action": args.get("action", "")})
    elif name == "audra_screenshot":
        fd, path = tempfile.mkstemp(prefix="audra-", suffix=".png")
        os.close(fd)
        reply = ask({"cmd": "screenshot", "path": path}, timeout=20.0)
        if reply.get("ok"):
            with open(path, "rb") as f:
                data = base64.b64encode(f.read()).decode()
            os.unlink(path)
            return [{"type": "image", "data": data, "mimeType": "image/png"}, {"type": "text", "text": json.dumps(reply)}]
    elif name == "audra_cat":
        reply = ask({"cmd": "cat", "action": args.get("action", "")})
    elif name == "audra_cat_state":
        reply = ask({"cmd": "cat_state"})
    elif name == "audra_cat_capture":
        return cat_capture(args)
    else:
        reply = {"ok": False, "error": f"unknown tool {name}"}
    return [{"type": "text", "text": json.dumps(reply, indent=1)}]


def on(value) -> bool:
    """A yes from JSON or the command line ("1", "true", "yes", "on")."""
    return value is True or (isinstance(value, (int, float)) and value != 0) or str(value).strip().lower() in ("1", "true", "yes", "on")


def cat_capture(args: dict) -> list:
    """Draws the simulation off-screen with the cat pinned to a pose."""
    binary = os.path.normpath(os.path.join(REPO, args.get("bin") or os.path.join("target", "release", "audra")))
    if not binary.startswith(REPO + os.sep) or not os.access(binary, os.X_OK):
        return [{"type": "text", "text": json.dumps({"ok": False, "error": f"no app at {binary}: cargo build --release -p audra"})}]
    cfgs = os.path.join(REPO, "target", "capture-cfg")
    settings = str(args.get("settings") or args.get("theme") or "dark")
    if os.sep in settings or settings in (".", "..") or not os.path.isdir(os.path.join(cfgs, settings)):
        there = sorted(os.listdir(cfgs)) if os.path.isdir(cfgs) else []
        return [{"type": "text", "text": json.dumps({"ok": False, "error": f"no settings folder {settings!r}; there are: {there}"})}]
    env = dict(os.environ)
    env.update({"XDG_CONFIG_HOME": os.path.join(cfgs, settings), "AUDRA_MOCK_DEMO": "1", "AUDRA_PROBE": "perches", "AUDRA_CAT": str(args.get("clock", 3))})
    pins = {"at": "AUDRA_CAT_AT", "mood": "AUDRA_CAT_MOOD", "act": "AUDRA_CAT_ACT", "kind": "AUDRA_CAT_KIND", "pet": "AUDRA_CAT_PET", "say": "AUDRA_CAT_SAY", "point": "AUDRA_CAT_POINT", "leap": "AUDRA_CAT_LEAP", "look": "AUDRA_CAT_LOOK"}
    for key, var in pins.items():
        if args.get(key) not in (None, ""):
            value = str(args[key])
            if key == "at" and value.count(",") == 1:
                value += ",0"
            env[var] = value
    if on(args.get("menu")):
        env["AUDRA_CAT_MENU"] = "1"
    if on(args.get("claw")):
        env["AUDRA_CAT_CLAW"] = "1"
    view = args.get("view") or "mixer"
    if view not in ("mixer", "matrix", "quick"):
        view = "mixer"
    size = args.get("size") or "1264x745"
    # The picture goes through the project's own target folder, never /tmp.
    scratch = os.path.join(REPO, "target", "mcp-cat")
    os.makedirs(scratch, exist_ok=True)
    fd, path = tempfile.mkstemp(prefix="capture-", suffix=".png", dir=scratch)
    os.close(fd)
    try:
        run = subprocess.run([binary, "--mock", "--view", view, "--size", size, "--screenshot", path], env=env, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=60)
        with open(path, "rb") as f:
            data = base64.b64encode(f.read()).decode()
    except (OSError, subprocess.TimeoutExpired) as e:
        return [{"type": "text", "text": json.dumps({"ok": False, "error": str(e)})}]
    finally:
        if os.path.exists(path):
            os.unlink(path)
    # Its spots only (ids under 99; 99 and up are the page and busy areas).
    probe = [line for line in run.stdout.splitlines() if line.startswith("usable") or (line.startswith("perch ") and line.split()[1].rstrip(":").isdigit() and int(line.split()[1].rstrip(":")) < 99)]
    return [{"type": "image", "data": data, "mimeType": "image/png"}, {"type": "text", "text": json.dumps({"ok": run.returncode == 0, "view": view, "size": size, "spots": probe})}]


def serve() -> None:
    """A minimal MCP server over stdio."""
    for line in sys.stdin:
        try:
            req = json.loads(line)
        except json.JSONDecodeError:
            continue
        rid, method = req.get("id"), req.get("method", "")
        if rid is None:
            continue  # a notification
        if method == "initialize":
            result = {
                "protocolVersion": req.get("params", {}).get("protocolVersion", "2024-11-05"),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "audra", "version": "0.1"},
            }
        elif method == "tools/list":
            result = {"tools": TOOLS}
        elif method == "tools/call":
            p = req.get("params", {})
            content = call(p.get("name", ""), p.get("arguments") or {})
            result = {"content": content, "isError": False}
        elif method == "ping":
            result = {}
        else:
            print(json.dumps({"jsonrpc": "2.0", "id": rid, "error": {"code": -32601, "message": method}}), flush=True)
            continue
        print(json.dumps({"jsonrpc": "2.0", "id": rid, "result": result}), flush=True)


def main() -> None:
    if len(sys.argv) == 1:
        serve()
        return
    cmd, rest = sys.argv[1], sys.argv[2:]
    if cmd == "press":
        out = ask({"cmd": "press", "key": rest[0]})
    elif cmd == "view":
        out = ask({"cmd": "view", "to": rest[0]})
    elif cmd == "screenshot":
        out = ask({"cmd": "screenshot", "path": os.path.abspath(rest[0])}, timeout=20.0)
    elif cmd == "snapshot":
        out = ask({"cmd": "snapshot", "n": int(rest[0])})
    elif cmd == "fx":
        out = ask({"cmd": "fx", "unit": rest[0], "on": rest[1] == "on"})
    elif cmd == "cat":
        out = ask({"cmd": "cat", "action": rest[0]}) if rest else ask({"cmd": "cat_state"})
    elif cmd == "strip":
        # strip PB1 split | join | fader -20 | pan 0 | pan_reset [out=N]
        if len(rest) < 2 or (rest[1] in ("fader", "pan") and len(rest) < 3):
            print("usage: strip PB1 split | join | fader DB | pan -100..100 | pan_reset [out=N]", file=sys.stderr)
            sys.exit(2)
        req = {"cmd": "strip", "strip": rest[0], "action": rest[1]}
        if rest[1] == "fader":
            req["db"] = float(rest[2])
        elif rest[1] == "pan":
            req["pan"] = int(rest[2])
        req.update({"out": int(a[4:]) for a in rest if a.startswith("out=")})
        out = ask(req)
    elif cmd == "input":
        # input IN1 read | eq on|off | band N DB [HZ] | low_cut HZ | autoset on|off
        if len(rest) < 2 or (rest[1] in ("eq", "low_cut", "autoset") and len(rest) < 3) or (rest[1] == "band" and len(rest) < 4):
            print("usage: input IN1 read | eq on|off | band 1-3 DB [HZ] | low_cut HZ (0 = off) | autoset on|off", file=sys.stderr)
            sys.exit(2)
        req = {"cmd": "input", "strip": rest[0], "action": rest[1]}
        if rest[1] in ("eq", "autoset"):
            if rest[2] not in ("on", "off"):
                print("on or off", file=sys.stderr)
                sys.exit(2)
            req["on"] = rest[2] == "on"
        elif rest[1] == "low_cut":
            req["hz"] = int(rest[2])
        elif rest[1] == "band":
            req.update({"band": int(rest[2]), "db": float(rest[3])})
            req["allow_boost"] = "allow_boost" in rest
            if len(rest) > 4 and rest[4].isdigit():
                req["hz"] = int(rest[4])
        out = ask(req)
    elif cmd == "record-eq":
        if not rest or rest[0] not in ("on", "off"):
            print("usage: record-eq on|off [allow_boost]", file=sys.stderr)
            sys.exit(2)
        out = ask({"cmd": "record_eq", "on": rest[0] == "on", "allow_boost": "allow_boost" in rest[1:]})
    elif cmd == "rec":
        out = ask({"cmd": "rec", "action": rest[0] if rest else "read"})
    elif cmd == "cat-capture":
        # cat-capture key=value ... OUT.png: the off-screen picture to a file.
        if not rest or "=" in rest[-1] or not rest[-1].endswith(".png") or any("=" not in a for a in rest[:-1]):
            print("usage: cat-capture [key=value ...] OUT.png   (keys: view size settings bin at clock mood act kind pet menu say point leap claw look)", file=sys.stderr)
            sys.exit(2)
        args = dict(a.split("=", 1) for a in rest[:-1])
        blocks = cat_capture(args)
        if blocks[0]["type"] == "image":
            with open(os.path.abspath(rest[-1]), "wb") as f:
                f.write(base64.b64decode(blocks[0]["data"]))
        out = json.loads(blocks[-1]["text"])
    else:
        out = ask({"cmd": cmd})
    print(json.dumps(out, indent=1))


if __name__ == "__main__":
    main()

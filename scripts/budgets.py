#!/usr/bin/env python3
"""Runs the Rust app against its made-up server, measures it, and fails when a limit of docs/RUST-REBUILD.md is broken.

    scripts/budgets.py FOLDER [--keys]

FOLDER holds witty-client and witty-mock-server, built for release. --keys presses arrow keys with xdotool, so it needs
X11. Set WITTY_DRAW=memory to measure a computer with no usable GPU. The app never makes a sound here.
"""
import os
import re
import statistics
import subprocess
import sys
import tempfile
import time

# What the document allows a low-end PC.
LIMITS = {
    "Memory on Home, idle (MB)": 90,
    "Frames drawn while idle": 0,
    "CPU while idle (%)": 0.5,
    "Start to first picture (ms)": 700,
    "A key press to focus having moved (ms)": 50,
    "The app itself (MB)": 45,
}
IDLE = 30
# Measured and shown, never failing: a feature is never cut to make the app smaller.
REPORTED = {"The app itself (MB)"}


def find_window(client, log):
    """The client's own window: asked by process, then by class, then the one the window manager focused.

    A step never waits blind: if the client has gone, or no window is found, it says so with the client's last words."""
    tries = [
        ["xdotool", "search", "--onlyvisible", "--pid", str(client.pid)],
        ["xdotool", "search", "--onlyvisible", "--class", "witty-client"],
        ["xdotool", "getactivewindow"],
    ]
    end = time.time() + 30
    while time.time() < end:
        if client.poll() is not None:
            sys.exit(f"The client ended (code {client.returncode}) before its window was found:\n{tail(log)}")
        for ask in tries:
            found = subprocess.run(ask, capture_output=True, text=True, timeout=10).stdout.split()
            if found:
                return found[-1]
        time.sleep(0.5)
    sys.exit(f"No window of the client's was found in 30 seconds:\n{tail(log)}")


def tail(log, lines=40):
    with open(log.name) as so_far:
        return "".join(so_far.readlines()[-lines:])


def ps(pid, what):
    return subprocess.run(["ps", "-o", what + "=", "-p", str(pid)], capture_output=True, text=True, check=True).stdout.strip()


def cpu_seconds(pid):
    """Processor time used so far. ps on Linux only counts whole seconds."""
    if os.path.exists(f"/proc/{pid}/stat"):
        with open(f"/proc/{pid}/stat") as stat:
            fields = stat.read().rsplit(")", 1)[1].split()
        return (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")
    minutes, seconds = ps(pid, "time").rsplit(":", 1)
    return sum(int(part) * 60 ** (at + 1) for at, part in enumerate(reversed(minutes.split(":")))) + float(seconds)


def wait_for(log, pattern, seconds=30):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        with open(log.name) as so_far:
            found = re.search(pattern, so_far.read())
        if found:
            return found
        time.sleep(0.05)
    with open(log.name) as so_far:
        sys.exit(f"Never saw {pattern!r} in:\n{so_far.read()}")


def frames(log):
    with open(log.name) as so_far:
        return len(re.findall(r"Frame \d+", so_far.read()))


def measure(folder, keys, log, server_log):
    server = subprocess.Popen([f"{folder}/witty-mock-server", "127.0.0.1:9899"], stdout=server_log, stderr=server_log)
    client = None
    try:
        # The device has met the server before: a new one would first ask whether to trust it.
        trusted = wait_for(server_log, r"trusted: (.+)\n")[1]
        data = tempfile.mkdtemp(prefix="witty-budgets-")
        with open(os.path.join(data, "trusted.json"), "w") as file:
            file.write(trusted)
        client = subprocess.Popen(
            [f"{folder}/witty-client"],
            stdout=log,
            stderr=log,
            env=os.environ
            | {
                "WITTY_ADDRESS": "http://127.0.0.1:9899",
                "WITTY_NAME": "Sam",
                "WITTY_PASSWORD": "made-up-password",
                "WITTY_MUTE": "1",
                # A folder of its own, so a run never reads or keeps a real sign-in.
                "WITTY_DATA": data,
                "RUST_LOG": "warn,witty_shell=debug,witty_client=info",
            },
        )
        found = {"Start to first picture (ms)": int(wait_for(log, r"First frame after (\d+) ms")[1])}
        wait_for(log, r"\S+ is here")
        time.sleep(10)
        found["Memory on Home, idle (MB)"] = int(ps(client.pid, "rss")) / 1024
        before = frames(log), cpu_seconds(client.pid)
        time.sleep(IDLE)
        found["Frames drawn while idle"] = frames(log) - before[0]
        found["CPU while idle (%)"] = (cpu_seconds(client.pid) - before[1]) / IDLE * 100
        if keys:
            window = find_window(client, log)
            subprocess.run(["xdotool", "windowfocus", "--sync", window], check=True, timeout=30)
            for key in ["Down"] * 8 + ["Right"] * 5 + ["Up"] * 8:
                subprocess.run(["xdotool", "key", key], check=True)
                time.sleep(0.4)
            with open(log.name) as so_far:
                late = sorted(int(ms) for ms in re.findall(r"Frame \d+, (\d+) ms after a key", so_far.read()))
            if len(late) < 15:
                sys.exit(f"Only {len(late)} key presses were answered")
            print(f"Key presses, in ms: {late}")
            found["A key press to focus having moved (ms)"] = statistics.median(late)
        found["The app itself (MB)"] = os.path.getsize(f"{folder}/witty-client") / 1e6
        if client.poll() is not None:
            sys.exit("The app closed by itself")
        return found
    finally:
        for process in (client, server):
            if process:
                process.kill()
                process.wait()


def main():
    with tempfile.NamedTemporaryFile("w", suffix=".log") as log, tempfile.NamedTemporaryFile("w", suffix=".log") as server_log:
        found = measure(sys.argv[1], "--keys" in sys.argv, log, server_log)
        with open(log.name) as said:
            print("".join(line for line in said if "Frame " not in line))
    table = ["| | Measured | Limit | |", "|---|---|---|---|"]
    for name, value in found.items():
        verdict = "reported" if name in REPORTED else "ok" if value <= LIMITS[name] else "**over**"
        table.append(f"| {name} | {value:.4g} | {LIMITS[name]} | {verdict} |")
    print("\n".join(table))
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as summary:
            summary.write("\n".join(table) + "\n")
    sys.exit(any(value > LIMITS[name] for name, value in found.items() if name not in REPORTED))


main()

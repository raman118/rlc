#!/usr/bin/env python3
"""Same-file, sequential native-window benchmarks. No user config/data writes."""
import argparse
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import time

parser = argparse.ArgumentParser()
parser.add_argument("file", type=Path)
parser.add_argument("--rlc", type=Path, default=Path("target/rlc-software"))
parser.add_argument("--rlc-vaapi", type=Path)
parser.add_argument("--mpv", default="mpv")
parser.add_argument("--vlc", required=True)
parser.add_argument("--output", type=Path, default=Path("target/bench"))
parser.add_argument("--runs", type=int, default=3)
args = parser.parse_args()
root = Path(__file__).resolve().parent.parent
args.output.mkdir(parents=True, exist_ok=True)
output = args.output.resolve()
media = args.file.resolve()
duration = float(json.loads(subprocess.check_output(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "json", str(media)]))["format"]["duration"])
env = os.environ.copy()
# Avoid modifying user configuration, histories, databases and shader caches.
for key, name in [("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"), ("XDG_CACHE_HOME", "cache"), ("MESA_SHADER_CACHE_DIR", "mesa-cache")]:
    directory = output / name
    directory.mkdir(exist_ok=True)
    env[key] = str(directory)
env["RUST_LOG"] = "rlc=info"
env["LC_ALL"] = "C"
# Use the same XWayland display for every renderer in this comparison.
env.pop("WAYLAND_DISPLAY", None)
players = [("rlc-software", [str(args.rlc.resolve()), "play", str(media), "--exit-at-eof", "--config", str(root / "tools/benchmark.toml")]),
           ("mpv-software", [args.mpv, "--no-config", "--hwdec=no", "--vo=gpu-next", "--gpu-api=vulkan", "--ao=pulse", "--volume=20", "--geometry=960x540", "--keep-open=no", "--script=" + str(root / "tools/mpv-benchmark.lua"), str(media)]),
           ("vlc-software", [args.vlc, "--ignore-config", "--no-plugins-cache", "--no-media-library", "--no-metadata-network-access", "-I", "oldrc", "--rc-fake-tty", "--play-and-exit", "--avcodec-hw=none", "--vout=opengl", "--aout=pulse", "--volume=51", "--width=960", "--height=540", str(media)])]
if args.rlc_vaapi:
    players.append(("rlc-vaapi", [str(args.rlc_vaapi.resolve()), "play", str(media), "--exit-at-eof", "--config", str(root / "tools/benchmark.toml")]))
results = []
for iteration in range(args.runs):
    for name, command in players:
        log_path = output / f"{name}-{iteration+1}.log"
        time_path = output / f"{name}-{iteration+1}.time.json"
        with log_path.open("w") as log:
            process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=log, stderr=subprocess.STDOUT, env=env)
            started = time.monotonic()
            sent_term = False
            while True:
                pid, status, usage = os.wait4(process.pid, os.WNOHANG)
                if pid:
                    process.returncode = os.waitstatus_to_exitcode(status)
                    break
                elapsed = time.monotonic()-started
                if elapsed > duration+23:
                    os.kill(process.pid, signal.SIGKILL)
                elif elapsed > duration+20 and not sent_term:
                    os.kill(process.pid, signal.SIGTERM)
                    sent_term = True
                if name == "vlc-software":
                    try:
                        process.stdin.write(b"stats\n")
                        process.stdin.flush()
                    except BrokenPipeError:
                        pass
                time.sleep(0.25)
            try:
                process.stdin.close()
            except BrokenPipeError:
                pass
        text = log_path.read_text(errors="replace")
        measurement = {"elapsed_s": round(time.monotonic()-started, 3), "user_s": usage.ru_utime,
                       "system_s": usage.ru_stime, "max_rss_kib": usage.ru_maxrss}
        time_path.write_text(json.dumps(measurement)+"\n")
        measurement.update(player=name, run=iteration+1, exit_code=process.returncode)
        elapsed = measurement.get("elapsed_s", 0)
        measurement["cpu_percent"] = round((measurement.get("user_s", 0)+measurement.get("system_s", 0))*100/elapsed, 2) if elapsed else None
        if name.startswith("rlc"):
            drops = re.findall(r"playback reached EOF.*?dropped=(\d+)", text)
            # tracing emits fields before the event text in this build.
            if not drops:
                drops = re.findall(r"playback reached EOF[^\n]*?dropped=(\d+)|dropped=(\d+)[^\n]*playback reached EOF", text)
                drops = [a or b for a, b in drops]
            measurement["dropped_frames"] = int(drops[-1]) if drops else None
            measurement["completed"] = "playback reached EOF" in text
        elif name.startswith("mpv"):
            drops = re.findall(r"RLC_BENCH drops=(-?\d+)", text)
            measurement["dropped_frames"] = int(drops[-1]) if drops and int(drops[-1]) >= 0 else None
            measurement["completed"] = elapsed > duration-2 and process.returncode == 0
        else:
            drops = re.findall(r"\|\s*frames lost\s*:\s*(\d+)", text)
            measurement["dropped_frames"] = int(drops[-1]) if drops else None
            measurement["completed"] = elapsed > duration-2 and process.returncode == 0
            measurement["drop_counter_scope"] = "last RC stats sample before EOF"
        results.append(measurement)
        (output / "results.json").write_text(json.dumps({"duration_s": duration, "runs": results}, indent=2)+"\n")
        print(json.dumps(measurement), flush=True)

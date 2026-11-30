#!/usr/bin/env python3
"""Same-file, sequential native-window benchmarks. No user config/data writes."""
import hashlib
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
parser.add_argument("--controlled-gl", action="store_true", help="pin Intel Mesa OpenGL via DRI_PRIME; verify renderer logs")
parser.add_argument("--vlc-lib-dir", type=Path, help="extracted VLC usr/lib; only applied to VLC")
args = parser.parse_args()
if not 1 <= args.runs <= 100:
    parser.error("--runs must be 1..100")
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
           ("mpv-software", [args.mpv, "--no-config", "--input-terminal=no", "--input-default-bindings=no", "--input-vo-keyboard=no", "--hwdec=no", "--vo=gpu-next", "--gpu-api=vulkan", "--ao=pulse", "--volume=20", "--geometry=960x540", "--keep-open=no", "--script=" + str(root / "tools/mpv-benchmark.lua"), str(media)]),
           ("vlc-software", [args.vlc, "--ignore-config", "--no-plugins-cache", "--no-media-library", "--no-metadata-network-access", "-I", "oldrc", "--rc-fake-tty", "--play-and-exit", "--avcodec-hw=none", "--vout=opengl", "--aout=pulse", "--volume=51", "--width=960", "--height=540", str(media)])]
if args.rlc_vaapi:
    players.append(("rlc-vaapi", [str(args.rlc_vaapi.resolve()), "play", str(media), "--exit-at-eof", "--config", str(root / "tools/benchmark.toml")]))
if args.controlled_gl:
    env["DRI_PRIME"] = "pci-0000_00_02_0"
    env["WGPU_BACKEND"] = "gl"
    env["RLC_GPU_NAME"] = "intel"
    env.pop("__NV_PRIME_RENDER_OFFLOAD", None)
    env.pop("__GLX_VENDOR_LIBRARY_NAME", None)
    mpv_command = players[1][1]
    mpv_command[mpv_command.index("--vo=gpu-next")] = "--vo=gpu"
    mpv_command[mpv_command.index("--gpu-api=vulkan")] = "--gpu-api=opengl"
    mpv_command += ["--gpu-context=x11egl", "--msg-level=vo/gpu=debug"]
    players[2][1].extend(["--verbose=2", "--no-video-title-show"])

def gpu_counters(pid):
    # Linux DRM fdinfo counters are cumulative engine ns, not GPU utilization %.
    # Deduplicate duplicated descriptors belonging to the same DRM client.
    clients = {}
    for path in Path(f"/proc/{pid}/fdinfo").glob("*"):
        try:
            text = path.read_text()
        except OSError:
            continue
        client = re.search(r"drm-client-id:\s*(\d+)", text)
        if client:
            device = re.search(r"drm-pdev:\s*(\S+)", text)
            key = ((device.group(1) if device else "unknown"), client.group(1))
            clients[key] = {k: int(v) for k, v in re.findall(r"drm-engine-([\w-]+):\s*(\d+) ns", text)}
    total = {}
    for (device, _), counters in clients.items():
        for engine, value in counters.items():
            key = device + "/" + engine
            total[key] = total.get(key, 0) + value
    return total

results = []
metadata = {"schema": 2, "duration_s": duration, "media_sha256": hashlib.sha256(media.read_bytes()).hexdigest(),
            "controlled_gl_requested": args.controlled_gl, "rlc_sha256": hashlib.sha256(args.rlc.read_bytes()).hexdigest(),
            "notes": "CPU/RSS include startup/shutdown; GPU is last sampled DRM engine counter; startup is a 250ms-polled decoder/upload marker (different per-player stages); acoustic latency not measured"}
for iteration in range(args.runs):
    for name, command in players:
        log_path = output / f"{name}-{iteration+1}.log"
        time_path = output / f"{name}-{iteration+1}.time.json"
        with log_path.open("w") as log:
            player_env = env.copy()
            if name.startswith("vlc") and args.vlc_lib_dir:
                lib = args.vlc_lib_dir.resolve()
                player_env["LD_LIBRARY_PATH"] = str(lib) + ":" + str(lib / "vlc")
                player_env["VLC_PLUGIN_PATH"] = str(lib / "vlc/plugins")
            started = time.monotonic()
            process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=log, stderr=subprocess.STDOUT, env=player_env, start_new_session=True)
            gpu = {}
            startup = None
            sent_term = False
            while True:
                pid, status, usage = os.wait4(process.pid, os.WNOHANG)
                if pid:
                    process.returncode = os.waitstatus_to_exitcode(status)
                    break
                if startup is None:
                    log.flush()
                    observed_log = log_path.read_text(errors="replace")
                    marker = ("first video frame ready" if name.startswith("rlc") else
                              "first_decoded_frame_ready" if name.startswith("mpv") else "Received first picture")
                    if marker in observed_log:
                        startup = round(time.monotonic() - started, 3)
                observed = gpu_counters(process.pid)
                for engine, value in observed.items():
                    gpu[engine] = max(gpu.get(engine, 0), value)
                elapsed = time.monotonic()-started
                if elapsed > duration+23:
                    os.killpg(process.pid, signal.SIGKILL)
                elif elapsed > duration+20 and not sent_term:
                    os.killpg(process.pid, signal.SIGTERM)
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
        measurement.update(player=name, run=iteration+1, exit_code=process.returncode, gpu_engine_ns=gpu, startup_ready_upper_bound_s=startup)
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
            latencies = [int(v) for v in re.findall(r"device_latency_us=(\d+)", text)]
            measurement["device_latency_us_samples"] = latencies
            drifts = [int(v) for v in re.findall(r"drift_us=(-?\d+)", text)]
            measurement["max_abs_logged_drift_us"] = max(map(abs, drifts), default=None)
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
        (output / "results.json").write_text(json.dumps(dict(metadata, runs=results), indent=2)+"\n")
        print(json.dumps(measurement), flush=True)

if any(r["exit_code"] != 0 or not r["completed"] or r["dropped_frames"] is None for r in results):
    raise SystemExit("incomplete run or missing drop counters; inspect logs")

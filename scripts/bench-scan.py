#!/usr/bin/env python3
"""Scan fixture trees of fixed size with the release dclean and print wall time, CPU time, and peak memory.

Run it with `make bench`, which builds target/release/dclean first. It needs os.wait4, so it runs on macOS and Linux.
"""

import json
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DCLEAN = ROOT / "target" / "release" / "dclean"
ROUNDS = 5
PROJECTS = 25  # each project holds about 4,000 files and 220 folders
FANOUT = 10  # folders on each of the two levels under src/ and the artifact folder
SRC_FILES = 25  # files in each leaf folder of src/
ARTIFACT_FILES = 15  # files in each leaf folder of node_modules/ or target/
CHAINS = 100  # the deep fixture: chains of nested folders (issue #134)
DEPTH = 250  # folders in each chain, with one file in each folder


class Counts:
    def __init__(self):
        self.folders = 0
        self.files = 0
        self.bytes = 0


def write_file(path, size, counts):
    path.write_bytes(b"x" * size)
    counts.files += 1
    counts.bytes += size


def make_dir(path, counts):
    path.mkdir()
    counts.folders += 1


def fill(top, files_per_leaf, counts):
    """Make top/a<i>/b<j>/f<k> with fixed sizes."""
    make_dir(top, counts)
    for i in range(FANOUT):
        level1 = top / f"a{i}"
        make_dir(level1, counts)
        for j in range(FANOUT):
            leaf = level1 / f"b{j}"
            make_dir(leaf, counts)
            for k in range(files_per_leaf):
                write_file(leaf / f"f{k}", (k % 4) * 256 + 64, counts)


def build_fixture(root):
    """Build the same tree on each run. Return its Counts, without the root folder."""
    counts = Counts()
    for p in range(PROJECTS):
        project = root / f"project{p}"
        make_dir(project, counts)
        # Half the projects are JavaScript and half are Rust, so the js and rust rules match.
        marker, artifact = ("package.json", "node_modules") if p % 2 == 0 else ("Cargo.toml", "target")
        write_file(project / marker, 128, counts)
        fill(project / "src", SRC_FILES, counts)
        fill(project / artifact, ARTIFACT_FILES, counts)
    return counts


def build_deep(root):
    """Make CHAINS chains of DEPTH nested folders with one file in each folder."""
    counts = Counts()
    for c in range(CHAINS):
        folder = root / f"chain{c}"
        for d in range(DEPTH):
            make_dir(folder, counts)
            write_file(folder / "f", 64, counts)
            folder = folder / "d"
    return counts


def build_flat(root):
    """Make the same number of folders and files as build_deep, each folder one level under a chain folder."""
    counts = Counts()
    for c in range(CHAINS):
        chain = root / f"chain{c}"
        make_dir(chain, counts)
        write_file(chain / "f", 64, counts)
        for d in range(1, DEPTH):
            folder = chain / f"d{d}"
            make_dir(folder, counts)
            write_file(folder / "f", 64, counts)
    return counts


def isolate(tmp):
    """Return a minimal env in which dclean measures only the fixture tree.

    HOME is an empty folder, so the worktree hints (~/.codex, ~/conductor) find nothing. The config
    switches off every rule that is not a project rule: the global caches and the container engines,
    which dclean finds in fixed folders whatever PATH holds.
    """
    home = tmp / "home"
    config = tmp / "config" / "dclean"
    config.mkdir(parents=True)
    home.mkdir()
    env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "HOME": str(home), "XDG_CONFIG_HOME": str(config.parent)}
    listing = subprocess.run([str(DCLEAN), "rules", "--json"], env=env, capture_output=True, check=True, text=True)
    others = sorted(r["id"] for r in json.loads(listing.stdout)["rules"] if r["kind"] != "project")
    (config / "config.toml").write_text(f"[rules]\ndisabled = {json.dumps(others)}\n")
    return env


def scan(fixture, env):
    """Run one scan. Return (wall seconds, cpu seconds, peak MiB) of that scan process alone."""
    start = time.perf_counter()
    child = subprocess.Popen([str(DCLEAN), "scan", "--json", str(fixture)], env=env, stdout=subprocess.DEVNULL)
    _, status, usage = os.wait4(child.pid, 0)
    wall = time.perf_counter() - start
    child.returncode = os.waitstatus_to_exitcode(status)
    if child.returncode != 0:
        sys.exit(child.returncode)
    # ru_maxrss is in bytes on macOS and in KiB on Linux.
    peak = usage.ru_maxrss / (1024 * 1024) if sys.platform == "darwin" else usage.ru_maxrss / 1024
    return wall, usage.ru_utime + usage.ru_stime, peak


def bench(name, tmp, build, env):
    """Build one fixture, scan it once to warm the file system cache, then print each round and the median.

    The lines of the default fixture carry no name, so they read as before the deep and flat fixtures came.
    """
    fixture = tmp / name
    fixture.mkdir()
    counts = build(fixture)
    prefix, label = ("", "") if name == "default" else (f"{name} ", f" {name}")
    print(f"{prefix}fixture: {counts.folders} folders, {counts.files} files, {counts.bytes} bytes")
    scan(fixture, env)  # warm-up: fills the file system cache
    walls, cpus, peaks = [], [], []
    for n in range(1, ROUNDS + 1):
        wall, cpu, peak = scan(fixture, env)
        walls.append(wall)
        cpus.append(cpu)
        peaks.append(peak)
        print(f"round {n}: wall {wall:.3f} s, cpu {cpu:.3f} s, peak memory {peak:.1f} MiB")
    print(
        f"median of {ROUNDS} rounds{label}: wall {statistics.median(walls):.3f} s, "
        f"cpu {statistics.median(cpus):.3f} s, peak memory {max(peaks):.1f} MiB"
    )
    shutil.rmtree(fixture)


def main():
    if not DCLEAN.is_file():
        sys.exit(f"{DCLEAN} is missing: run `cargo build --release -p dclean` or `make bench`")
    tmp = Path(tempfile.mkdtemp(prefix="dclean-bench-"))
    try:
        env = isolate(tmp)
        bench("default", tmp, build_fixture, env)
        # The deep and flat fixtures hold the same number of entries, so their cpu times compare directly.
        bench("deep", tmp, build_deep, env)
        bench("flat", tmp, build_flat, env)
    finally:
        shutil.rmtree(tmp)


if __name__ == "__main__":
    main()

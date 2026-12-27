"""Merge official Smooth changes into the custom branch and build a tested Windows executable."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time


ROOT = Path(__file__).resolve().parent
FORK = "https://github.com/Asharp97/smooth.git"
UPSTREAM = "https://github.com/fursonek/smooth.git"


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def run(*args):
    subprocess.run(args, check=True)


def verify_remote(name, expected):
    url = git("remote", "get-url", name)
    if url.removesuffix(".git").lower() != expected.removesuffix(".git").lower():
        raise SystemExit(f"Check the {name} remote. Expected {expected}")


def start_build(build):
    folder = ROOT / "out" / "custom"
    folder.mkdir(parents=True, exist_ok=True)
    live = folder / "smooth.exe"
    previous = folder / "smooth.previous.exe"
    candidate = folder / "smooth.candidate.exe"
    shutil.copy2(build, candidate)
    run(candidate, "--quit")
    # Smooth's watchdog briefly holds the previous executable after the main process exits.
    if live.exists():
        for attempt in range(60):
            try:
                live.replace(previous)
                break
            except PermissionError:
                if attempt == 59:
                    raise
                time.sleep(0.2)
    try:
        candidate.replace(live)
        process = subprocess.Popen([live])
        time.sleep(3)
        if process.poll() is not None:
            raise RuntimeError("Smooth exited during startup.")
    except (OSError, RuntimeError):
        if previous.exists():
            shutil.copy2(previous, live)
            subprocess.Popen([live])
        raise
    print(f"Running {live}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true", help="restart Smooth with the tested build")
    parser.add_argument("--push", action="store_true", help="back up the tested custom branch to the fork")
    args = parser.parse_args()
    os.chdir(ROOT)
    if git("branch", "--show-current") != "custom":
        raise SystemExit("Switch to the custom branch first.")
    if git("status", "--porcelain") or Path(git("rev-parse", "--git-path", "MERGE_HEAD")).exists():
        raise SystemExit("Save and commit your work or finish the pending merge first.")
    verify_remote("origin", FORK)
    verify_remote("upstream", UPSTREAM)
    if args.push and git("remote", "get-url", "--push", "--all", "origin") != FORK:
        raise SystemExit("Check the fork push URL before publishing.")
    run("git", "fetch", "--no-tags", "origin", "refs/heads/custom:refs/remotes/origin/custom")
    run("git", "merge", "--ff-only", "origin/custom")
    run("git", "fetch", "--no-tags", "upstream", "refs/heads/main:refs/remotes/upstream/main")
    merging = git("rev-list", "--count", "HEAD..upstream/main") != "0"
    if merging:
        backup = "backup/before-" + git("rev-parse", "--short", "upstream/main")
        if git("branch", "--list", backup):
            backup += "-" + str(time.time_ns())
        run("git", "branch", backup, "HEAD")
        print(f"Saved {backup}", flush=True)
        run("git", "merge", "--no-ff", "--no-commit", "upstream/main")
    else:
        print("All official commits are already included.", flush=True)
    run("git", "diff", "--cached", "--check")
    run("cargo", "test", "--workspace", "--locked", "--quiet")
    run("cargo", "build", "--release", "--locked", "-p", "smooth-shell", "--target-dir", "target")
    build = ROOT / "target" / "release" / "smooth.exe"
    run(build, "--version")
    if merging:
        run("git", "commit", "--no-edit")
    if args.push:
        run("git", "push", "origin", "refs/heads/custom:refs/heads/custom")
    if args.run:
        start_build(build)
    print("Custom build", git("rev-parse", "--short", "HEAD"), build)


if __name__ == "__main__":
    try:
        main()
    except (subprocess.CalledProcessError, OSError, RuntimeError) as error:
        sys.exit(f"Update stopped. {error} See UPDATING.md for recovery.")

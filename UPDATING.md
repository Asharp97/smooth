# Keeping Smooth up to date

Work on [custom](https://github.com/Asharp97/smooth/tree/custom). The fork's `main` can follow the original project independently. GitHub's **Sync fork** on `main` alone will leave your custom build unchanged.

## Update this computer

Commit any new feature work first. In PowerShell, from the repository folder, run

```powershell
python update_smooth.py --push --run
```

This brings in the latest commits from the original project's `main`, including changes between releases. Smooth still shows official release notes. Installing the official executable manually would replace your running features.

The command checks the branch, remotes and working tree, then fast-forwards from your fork if necessary. Before merging official changes it saves a local backup branch. It runs the workspace tests and builds the release executable before committing the merge. It pushes only `custom` to `Asharp97/smooth` and restarts Smooth from `out\custom\smooth.exe`. Your settings stay in `%LOCALAPPDATA%\Smooth`.

Omit `--push` to keep commits local. Omit `--run` to leave the current app running. Keep using the copy in `out\custom` so the compiler can replace `target\release\smooth.exe` on the next update.

## If an update stops

Run `git status` first. If a merge is in progress, `git merge --abort` returns to the pre-merge source. To keep the update, resolve the marked files, stage the resolved files, run `cargo test --workspace --locked`, then `git commit` and repeat the update command. If the fork has diverged, reconcile `origin/custom` with your local commits before retrying. Avoid force pushing.

The initial feature snapshot is [78e8ac6](https://github.com/Asharp97/smooth/commit/78e8ac61cb1a8b6b667f60f244135ad52b118454). List later local checkpoints with `git branch --list 'backup/*'`. To inspect an older commit safely, use `git switch -c recovery <commit>` with a clean tree. The previous local executable, when available, is `out\custom\smooth.previous.exe`.

## Restore on a new computer

Install Git, Python 3.9 or newer, Rust stable and the Visual Studio C++ build tools on Windows. Then run

```powershell
git clone --branch custom https://github.com/Asharp97/smooth.git
Set-Location smooth
git remote add upstream https://github.com/fursonek/smooth.git
python update_smooth.py --run
```

"""Preview the next Windows release locally, or publish it on explicit request."""
import argparse
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
VERSION = re.compile(r"(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)")
MANIFESTS = ("Cargo.toml", "Cargo.lock")


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, encoding="utf-8").strip()


def version_number(text):
    if not VERSION.fullmatch(text):
        raise ValueError(f"Invalid release version {text!r}. Expected X.Y.Z.")
    return tuple(map(int, text.split(".")))


def next_version(current, tags, requested=None):
    versions = [version_number(current)]
    for tag in tags:
        tag = tag.removeprefix("v")
        if VERSION.fullmatch(tag):
            versions.append(version_number(tag))
    major, minor, patch = base = max(versions)
    result = requested if requested is not None else f"{major}.{minor}.{patch + 1}"
    number = version_number(result)
    if number <= base or max(number) > 65535:
        raise ValueError("Choose a newer version with each Windows version field in 0..65535.")
    return result


def project_version(folder):
    package = tomllib.loads((folder / "Cargo.toml").read_text("utf-8"))["package"]
    packages = tomllib.loads((folder / "Cargo.lock").read_text("utf-8"))["package"]
    locked = [p["version"] for p in packages if p["name"] == package["name"] and "source" not in p]
    if locked != [package["version"]]:
        raise ValueError("The project versions in Cargo.toml and Cargo.lock disagree.")
    return package["version"]


def update_versions(folder, version):
    old = re.escape(project_version(folder))
    for filename, header in zip(MANIFESTS, (r"\[package\]", r"\[\[package\]\]")):
        file = folder / filename
        text = file.read_bytes().decode("utf-8")
        pattern = rf'(?m)^({header}\r?\nname = "translate"\r?\nversion = "){old}"'
        updated, count = re.subn(pattern, rf'\g<1>{version}"', text)
        if count != 1:
            raise ValueError(f"Expected one translate package in {filename}.")
        file.write_bytes(updated.encode("utf-8"))


def check_build(folder, tag, output):
    version_number(tag)
    if project_version(folder) != tag:
        raise ValueError(f"The release tag {tag} must match both Cargo files.")
    if not shutil.which("cargo"):
        tools = ROOT / ".cargo/tools"
        os.environ["CARGO_HOME"] = str(tools / "cargo")
        rust = tools / "rustup/toolchains/stable-x86_64-pc-windows-msvc/bin"
        os.environ["PATH"] = str(rust) + os.pathsep + os.environ["PATH"]
    os.environ["CARGO_TARGET_DIR"] = str(output)
    subprocess.run([sys.executable, "-B", ROOT / "scripts/test_release.py"], cwd=folder, check=True)
    subprocess.run(["node", ROOT / "scripts/test_pinyin.cjs"], cwd=folder, check=True)
    for command in (
        "node --check web/app.js",
        "cargo fmt --check",
        "cargo clippy --locked --release --all-targets -- -D warnings",
        "cargo test --locked --release",
        "cargo build --locked --release",
    ):
        subprocess.run(command.split(), cwd=folder, check=True)
    exe = output / "release/Translate.exe"
    info = subprocess.check_output([
        "powershell.exe", "-NoProfile", "-Command",
        "$info = (Get-Item -LiteralPath .\\Translate.exe).VersionInfo; $info.FileVersion; $info.ProductVersion",
    ], cwd=exe.parent, encoding="utf-8").splitlines()
    if info != [tag, tag]:
        raise ValueError(f"Expected Windows file and product versions {tag}, found {info}.")
    binary = exe.read_bytes()
    pe = int.from_bytes(binary[60:64], "little")
    if binary[pe:pe + 6] != b"PE\x00\x00\x64\x86":
        raise ValueError("Expected a Windows x64 executable.")
    digest = hashlib.sha256(binary).hexdigest()
    exe.with_suffix(".exe.sha256").write_text(f"{digest}  Translate.exe\n", "ascii", newline="\n")
    print(f"Verified Translate {tag} ({exe.stat().st_size} bytes) SHA-256 {digest}")


def prepare(version):
    # Exercise the version change without editing the working tree or the local release EXE.
    target = ROOT / "target"
    target.mkdir(exist_ok=True)
    if target.resolve().parent != ROOT:
        raise ValueError("Preview directory must be inside the project.")
    with tempfile.TemporaryDirectory(dir=target, prefix="preview-") as workspace:
        folder = Path(workspace)
        for filename in (*MANIFESTS, "build.rs", "app.ico"):
            shutil.copyfile(ROOT / filename, folder / filename)
        for name in ("src", "web"):
            shutil.copytree(ROOT / name, folder / name)
        update_versions(folder, version)
        check_build(folder, version, target / "release-preview")
        return {name: (folder / name).read_bytes() for name in MANIFESTS}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--publish", action="store_true", help="commit and push main and the release tag")
    mode.add_argument("--check-tag", help="validate and build an existing tag in GitHub Actions")
    parser.add_argument("--version", help="select a specific newer X.Y.Z instead of the next patch")
    args = parser.parse_args()
    if args.check_tag is not None:
        check_build(ROOT, args.check_tag, ROOT / "target")
        return

    if args.publish:
        if git("branch", "--show-current") != "main" or git("status", "--porcelain"):
            raise ValueError("Commit the intended release changes on main before publishing.")
        git("fetch", "--no-tags", "origin", "main")
        git("merge-base", "--is-ancestor", "FETCH_HEAD", "HEAD")
        head = git("rev-parse", "HEAD")

    remote = git("ls-remote", "--refs", "--tags", "origin")
    tags = [line.split("refs/tags/", 1)[1] for line in remote.splitlines()]
    tags.extend(git("tag", "--list").splitlines())
    version = next_version(project_version(ROOT), tags, args.version)
    print(f"{'Publish' if args.publish else 'Preview'} Translate {version}", flush=True)
    changes = prepare(version)
    if not args.publish:
        print("Preview only. No version files, commits, tags or remote refs changed.")
        return

    if head != git("rev-parse", "HEAD") or git("status", "--porcelain"):
        raise ValueError("The working tree changed while building. Review before publishing.")
    for name, content in changes.items():
        (ROOT / name).write_bytes(content)
    git("commit", "-m", f"release: Translate {version}", "--", *MANIFESTS)
    # A tag conflict or non-fast-forward must reject both refs together.
    commit = git("rev-parse", "HEAD")
    git("push", "--atomic", "--no-follow-tags", "origin", f"{commit}:refs/heads/main", f"{commit}:refs/tags/{version}")
    git("tag", version, commit)
    print(f"GitHub Actions will publish https://github.com/qcbf/Translate/releases/tag/{version}")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))

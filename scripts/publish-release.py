"""Publish validated Tauri bundles and SHA-256 checksums in one release."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
from datetime import datetime, timezone


def gh(*args):
    return subprocess.check_output(["gh", *args], text=True)


def one(directory, pattern):
    matches = list(directory.rglob(pattern))
    if len(matches) != 1:
        raise ValueError(f"Expected one {pattern} in {directory}, found {len(matches)}")
    if not matches[0].stat().st_size:
        raise ValueError(f"Empty file: {matches[0]}")
    return matches[0]


def sha256(path):
    with path.open("rb") as stream:
        digest = hashlib.sha256()
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
        return digest.hexdigest()


def main():
    version = os.environ["VERSION"]
    revision = os.environ["GITHUB_SHA"]
    repo = os.environ["GITHUB_REPOSITORY"]
    tag = f"v{version}"
    base = f"https://github.com/{repo}/releases/download/{tag}"
    notes = os.environ["RELEASE_NOTES"].strip()
    if json.loads(Path("apps/app/tauri.conf.json").read_text())["version"] != version:
        raise ValueError("Version mismatch")

    def artifact(platform):
        return Path("artifacts", f"blockera-{platform}-{revision}")

    files = {}
    platforms = {}
    for platform, extension in [
        ("windows", ".exe"),
        ("darwin-aarch64", ".app.tar.gz"),
        ("darwin-x86_64", ".app.tar.gz"),
        ("linux-x86_64", ".AppImage"),
    ]:
        directory = artifact(platform)
        bundle = one(directory, f"*{extension}")
        signature = one(directory, f"*{extension}.sig")
        if signature.name != bundle.name + ".sig":
            raise ValueError(f"Signature name mismatch for {bundle}")
        # GitHub replaces spaces with dots in uploaded asset names.
        # Use the final names for both SHA256SUMS and the updater URLs.
        name = bundle.name.replace(" ", ".")
        if platform.startswith("darwin-"):
            prefix = f"BlockEra.Launcher_{version}_{platform}"
            name = prefix + extension
            files[prefix + ".dmg"] = one(directory, "*.dmg")
        elif platform == "linux-x86_64":
            deb = one(directory, "*.deb")
            files[deb.name.replace(" ", ".")] = deb
        files[name] = bundle
        files[name + ".sig"] = signature
        entry = {"url": f"{base}/{name}", "signature": signature.read_text().strip()}
        if not entry["signature"]:
            raise ValueError(f"Missing signature for {bundle}")
        if platform == "windows":
            platforms["windows-x86_64"] = entry
            platforms["windows-x86_64-nsis"] = entry
        else:
            platforms[platform] = entry

    tags = gh("api", f"repos/{repo}/releases", "--paginate", "--jq", ".[].tag_name")
    existing = tag in tags.splitlines()
    if existing:
        release = json.loads(gh("release", "view", tag, "--json", "assets,body,isDraft"))
        if release["isDraft"]:
            raise ValueError(f"Review existing draft {tag} before publishing")
        # Keep the original Windows installer, matching signature and update URL.
        original = Path("published")
        original.mkdir(exist_ok=True)
        gh("release", "download", tag, "--dir", str(original), "--pattern", "*.exe*",
           "--pattern", "latest.json")
        old = json.loads((original / "latest.json").read_text())
        if old["version"] != version:
            raise ValueError("Existing updater version mismatch")
        windows = old["platforms"]["windows-x86_64"]
        exe = one(original, "*.exe")
        sig = one(original, "*.exe.sig")
        if windows["url"] != f"{base}/{exe.name}" or windows["signature"] != sig.read_text().strip():
            raise ValueError("Existing Windows installer and metadata disagree")
        for path in (one(artifact("windows"), "*.exe"), one(artifact("windows"), "*.exe.sig")):
            del files[path.name]
        files.update({exe.name: exe, sig.name: sig})
        platforms.update({key: value for key, value in old["platforms"].items() if key.startswith("windows-")})
        notes = release["body"].strip()
        if "SHA256SUMS" not in notes:
            notes += "\n\n" + os.environ["RELEASE_NOTES"].strip().split("\n\n")[-1]
        published = {asset["name"] for asset in release["assets"]}
        if published.intersection(files) - {exe.name, sig.name}:
            raise ValueError("Refusing to overwrite published binary files")
    else:
        published = set()

    metadata = {
        "version": version,
        "pub_date": old["pub_date"] if existing else datetime.now(timezone.utc).isoformat(),
        "notes": notes,
        "platforms": platforms,
    }
    latest = Path("latest.json")
    latest.write_text(json.dumps(metadata, ensure_ascii=False, indent=2) + "\n")
    files[latest.name] = latest
    checksums = Path("SHA256SUMS")
    checksums.write_text("".join(f"{sha256(path)}  {name}\n" for name, path in sorted(files.items())))
    files[checksums.name] = checksums

    staging = Path("release-files")
    staging.mkdir()
    uploads = []
    for name, path in files.items():
        if name in published and name not in ("latest.json", "SHA256SUMS"):
            continue
        target = staging / name
        path.rename(target)
        uploads.append(str(target))
    if existing:
        binaries = [p for p in uploads if Path(p).name not in ("latest.json", "SHA256SUMS")]
        gh("release", "upload", tag, *binaries)
        gh("release", "upload", tag, str(staging / "latest.json"), str(staging / "SHA256SUMS"), "--clobber")
        gh("release", "edit", tag, "--notes", notes)
    else:
        gh("release", "create", tag, *uploads, "--target", revision,
           "--title", f"BlockEra Launcher {tag}", "--notes", notes)


if __name__ == "__main__":
    main()

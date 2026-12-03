"""Package the custom Rust engine. Usage: python package.py RELEASE_DIR UPSTREAM_ZIP OUTPUT_DIR."""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parent
BASE = ROOT.parent
RELEASE, UPSTREAM, OUTPUT = (Path(p).resolve() for p in sys.argv[1:4])
license_stage = list(sys.argv[4:])
if license_stage and len(license_stage) != 2:
    raise SystemExit("For a GNU build append MINGW_LICENSE_FILE RUST_SYSROOT.")
if hashlib.sha256(UPSTREAM.read_bytes()).hexdigest() != "cdf122c92662e2a914a221cc4fc14be0863d1fd30dde44390b746d2b0b1280ab":
    raise SystemExit("Expected the original PecoFence v0.5.4 x64 portable ZIP.")
OUTPUT.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory(prefix="glassgroups-package-") as tmp:
    stage = Path(tmp)
    engine = stage / "engine"
    engine.mkdir()
    for name in ["pecofence.exe", "pecofence-cli.exe", "pecofence-watchdog.exe"]:
        shutil.copy2(RELEASE / name, engine / name)
    with zipfile.ZipFile(UPSTREAM) as archive:
        if hashlib.sha256((engine / "pecofence.exe").read_bytes()).digest() == hashlib.sha256(archive.read("pecofence.exe")).digest():
            raise SystemExit("The engine is the unmodified binary; build the GlassGroups source first.")
        (engine / "WebView2Loader.dll").write_bytes(archive.read("WebView2Loader.dll"))
        for name in ["THIRD-PARTY-LICENSES.txt", "LICENSE-WebView2Loader.txt"]:
            (stage / name).write_bytes(archive.read(name))
    for name in ["NOTICE.txt","GlassGroups.ico"]:
        shutil.copy2(ROOT / name, stage / name)
    if license_stage:
        mingw, sdk = (Path(x).resolve() for x in license_stage)
        docs = sdk / "share/doc"
        with (stage / "THIRD-PARTY-LICENSES.txt").open("a", encoding="utf-8") as notices:
            for item in [mingw, docs / "COPYING.RUNTIME", docs / "COPYING3"]:
                notices.write("\n\n" + item.name + "\n" + item.read_text(encoding="utf-8", errors="replace"))
        shutil.copy2(docs / "rust/COPYRIGHT-library.html", stage / "Rust-Standard-Library.html")
    (stage / "开始使用.txt").write_text((ROOT / "使用说明.txt").read_text(encoding="utf-8"), encoding="utf-8-sig")
    shutil.copy2(BASE / "LICENSE", stage / "LICENSE")
    csc = Path(os.environ["WINDIR"]) / "Microsoft.NET/Framework64/v4.0.30319/csc.exe"
    subprocess.run([str(csc), "/nologo", "/target:winexe", "/platform:x64", "/optimize+","/codepage:65001",
                    "/reference:System.Windows.Forms.dll", "/win32icon:" + str(stage / "GlassGroups.ico"),
                    "/out:" + str(stage / "GlassGroups.exe"), str(ROOT / "Launcher.cs")], check=True)
    archive_file = OUTPUT / "GlassGroups-0.5.1-windows-x64.zip"
    with zipfile.ZipFile(archive_file, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=8) as out:
        for f in sorted(stage.rglob("*")):
            if f.is_file():
                out.write(f, f.relative_to(stage))
    installer = OUTPUT / "GlassGroups-0.5.1-x64-Setup.exe"
    nsis = shutil.which("makensis") or os.environ.get("MAKENSIS")
    if not nsis:
        raise SystemExit("NSIS 3 makensis is required.")
    subprocess.run([nsis, "/V2", "/INPUTCHARSET", "UTF8", "/DSTAGE=" + str(stage), "/DOUTPUT=" + str(installer),
                    str(ROOT / "installer.nsi")], check=True)
    with zipfile.ZipFile(archive_file) as out:
        assert out.testzip() is None
    for f in (archive_file, installer):
        print(f.name, f.stat().st_size, hashlib.sha256(f.read_bytes()).hexdigest())


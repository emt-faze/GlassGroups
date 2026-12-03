"""Check that confirmed group deletion also removes its native windows immediately.

Run on Windows with an unpacked GlassGroups build. Uses its own named instance,
profile and temporary files. The optional --observe flag records an older build.
"""
import argparse
import ctypes as C
from ctypes import wintypes as W
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
import uuid


def native_windows(pid):
    windows = {}
    visit_type = C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)

    @visit_type
    def visit(hwnd, _):
        owner = W.DWORD()
        user.GetWindowThreadProcessId(hwnd, C.byref(owner))
        if owner.value == pid:
            name = C.create_unicode_buffer(180)
            user.GetClassNameW(hwnd, name, len(name))
            cls = name.value
            if cls in ("PecoFence.Fence", "PecoFence.Shadow"):
                user.GetWindowTextW(hwnd, name, len(name))
                windows[hwnd] = (cls, name.value)
        return True

    user.EnumWindows(visit, 0)
    return windows


def wait_for(query, timeout=8):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        result = query()
        if result:
            return result
        time.sleep(.005)
    raise AssertionError(f"timed out waiting for {query}")


def run_check(package, observe):
    launcher = package / "GlassGroups.exe"
    cli = package / "engine" / "pecofence-cli.exe"
    assert cli.is_file() and launcher.is_file()
    tag = "ggDelete" + uuid.uuid4().hex[:12]
    flags = subprocess.CREATE_NO_WINDOW
    with tempfile.TemporaryDirectory(prefix="gg-deletion-") as tmp:
        base = Path(tmp).resolve()
        profile = base / "profile"
        files = base / "folder"
        files.mkdir()
        keep = files / "untouched.txt"
        keep.write_text("keep")
        env = dict(os.environ, GLASSGROUPS_PROFILE=str(profile), GLASSGROUPS_INSTANCE=tag,
                   PECOFENCE_INSTANCE=tag, RUST_LOG="warn,pecofence::test=info")
        proc = subprocess.Popen([launcher, "--wait", "--no-hide-icons", "--exit-after", "90000"], env=env, creationflags=flags)

        def rpc(*args, optional=False):
            r = subprocess.run([cli, "--instance", tag, "--timeout", "1200", "--ascii", *args],
                               capture_output=True, timeout=5, creationflags=flags)
            if r.returncode:
                if optional:
                    return None
                raise AssertionError((args, r.stdout, r.stderr))
            data = json.loads(r.stdout)
            return data.get("result", data) if isinstance(data, dict) else data

        try:
            status = wait_for(lambda: rpc("status", optional=True), 25)
            assert Path(status["configPath"]).parent == profile
            engine = status["pid"]
            results = []
            for mode in ("expanded", "rolled"):
                before = native_windows(engine)
                title = tag + "-" + mode
                rpc("fence", "create", "--title", title, "--portal", str(files), "--rect", "320,240,560,320")
                group = rpc("fence", "get", title)
                assert Path(group["portal"]["path"]) == files
                hwnd = wait_for(lambda: next((h for h,v in native_windows(engine).items()
                                             if v == ("PecoFence.Fence", title)), None))
                shadow = wait_for(lambda: next((h for h,(cls,_) in native_windows(engine).items()
                                               if h not in before and cls == "PecoFence.Shadow"), None))
                rpc("fence", "roll" if mode == "rolled" else "unroll", group["id"])
                time.sleep(.65)
                assert user.IsWindowVisible(hwnd)
                if mode == "expanded":
                    probe = files / "ephemeral.txt"
                    probe.write_text("test")
                    def names():
                        return [v["name"] for v in rpc("item", "list", "--fence", group["id"])]
                    wait_for(lambda: probe.name in names())
                    probe.unlink()
                    start = time.perf_counter()
                    wait_for(lambda: probe.name not in names())
                    print("portal removal reported in %.1f ms" % ((time.perf_counter()-start)*1000), flush=True)
                removed = rpc("fence", "delete", group["id"])
                assert removed["deleted"] == group["id"]
                start = time.perf_counter()
                visible = [bool(user.IsWindowVisible(h)) for h in (hwnd, shadow)]
                alive = [bool(user.IsWindow(h)) for h in (hwnd, shadow)]
                wait_for(lambda: not any(user.IsWindowVisible(h) for h in (hwnd, shadow)))
                elapsed = round((time.perf_counter()-start)*1000, 1)
                wait_for(lambda: not any(user.IsWindow(h) for h in (hwnd, shadow)))
                result = dict(mode=mode, visible_at_reply=visible, alive_at_reply=alive, ms_to_hidden=elapsed)
                print(json.dumps(result), flush=True)
                results.append(result)
                assert rpc("fence", "get", group["id"], optional=True) is None
                assert keep.read_text() == "keep"
            # Exercise the window menu's own delete command. Both dumps run on the same
            # UI turn: a queued fade cannot complete between the removal and the assertion.
            menu_title = tag + "-menu"
            rpc("fence", "create", "--title", menu_title, "--portal", str(files))
            wait_for(lambda: (profile / "config.json").exists() and menu_title in (profile / "config.json").read_text(encoding="utf-8-sig"))
            assert subprocess.run([launcher, "--quit"], env=env, timeout=15, creationflags=flags).returncode == 0
            assert proc.wait(timeout=20) == 0
            script = base / "menu-test.txt"
            script.write_text(f"sleep 600\ndump before_menu\nmenu-delete {menu_title}\ndump after_menu\nexit\n")
            proc = subprocess.Popen([launcher, "--wait", "--no-hide-icons", "--test-script", script,
                                     "--exit-after", "12000"], env=env, creationflags=flags)
            assert proc.wait(timeout=16) == 0
            log = "\n".join(f.read_text(encoding="utf-8", errors="replace") for f in profile.glob("*.log"))
            def dumped(tag):
                return [line for line in log.splitlines() if f"[{tag}]" in line and f'title="{menu_title}"' in line]
            assert any(" live hwnd=" in line for line in dumped("before_menu")), (
                [f.name for f in profile.glob("*.log")], len(log), "test script loaded" in log,
                [line.split("title=")[-1][:46] for line in log.splitlines() if "[before_menu]" in line])
            assert "[after_menu] outline=" in log
            survivors = dumped("after_menu")
            print("menu windows still present in same UI turn:", len(survivors), flush=True)
            assert keep.read_text() == "keep"
            if not observe:
                assert all(not any(r["alive_at_reply"]) for r in results), results
                assert not survivors, survivors
        finally:
            subprocess.run([launcher, "--quit"], env=env, timeout=15, creationflags=flags)
            proc.wait(timeout=20)


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("package", type=Path)
    p.add_argument("--observe", action="store_true")
    args = p.parse_args()
    user = C.WinDLL("user32", use_last_error=True)
    for call in ("IsWindow", "IsWindowVisible"):
        func = getattr(user, call)
        func.argtypes = [W.HWND]
        func.restype = W.BOOL
    user.GetWindowThreadProcessId.argtypes = [W.HWND, C.POINTER(W.DWORD)]
    user.GetClassNameW.argtypes = [W.HWND, W.LPWSTR, C.c_int]
    user.GetWindowTextW.argtypes = [W.HWND, W.LPWSTR, C.c_int]
    run_check(args.package.resolve(), args.observe)


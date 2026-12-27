"""Builds the Android app: python tools/build_apk.py [x86_64|aarch64]

Needs ANDROID_HOME, ANDROID_NDK_HOME and JAVA_HOME, and the Rust target
<arch>-linux-android. The app holds none of the game, see docs/android.md.
"""
import os
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

ABIS = {"x86_64": "x86_64", "aarch64": "arm64-v8a"}
API = 31
ROOT = Path(__file__).resolve().parent.parent
CRATE = ROOT / "crates" / "tfh-android"
WINDOWS = os.name == "nt"


def newest(folder):
    return max(folder.iterdir(), key=lambda path: [int(n) for n in "".join(c if c.isdigit() else " " for c in path.name).split()])


def run(*command, **options):
    subprocess.run([str(word) for word in command], check=True, **options)


def build_library(arch):
    target = f"{arch}-linux-android"
    tools = next((Path(os.environ["ANDROID_NDK_HOME"]) / "toolchains/llvm/prebuilt").iterdir()) / "bin"
    clang = tools / f"{target}{API}-clang{'.cmd' if WINDOWS else ''}"
    name = target.replace("-", "_")
    env = dict(os.environ)
    env[f"CARGO_TARGET_{name.upper()}_LINKER"] = str(clang)
    env[f"CC_{name}"] = str(clang)
    env[f"AR_{name}"] = str(tools / f"llvm-ar{'.exe' if WINDOWS else ''}")
    folder = ROOT / "target" / "android"
    env["CARGO_TARGET_DIR"] = str(folder)
    # keeps the builder's user name out of the app
    env["CARGO_ENCODED_RUSTFLAGS"] = f"--remap-path-prefix={Path.home()}=home"
    run("cargo", "build", "--release", "--target", target, "-p", "tfh-android", cwd=ROOT, env=env)
    library = folder / "libtfh_android.so"
    run(tools / f"llvm-strip{'.exe' if WINDOWS else ''}", "-o", library, folder / target / "release" / "libtfh_android.so")
    return library


def main():
    arch = sys.argv[1] if len(sys.argv) > 1 else "aarch64"
    sdk = Path(os.environ["ANDROID_HOME"])
    tools = newest(sdk / "build-tools")
    exe, bat = (".exe", ".bat") if WINDOWS else ("", "")
    library = build_library(arch)

    out = ROOT / "target" / "android" / f"Tri-Force-Madness-{arch}.apk"
    loose, key = out.with_suffix(".loose"), ROOT / "target" / "android" / "test.keystore"
    run(tools / f"aapt2{exe}", "link", "-o", loose, "--manifest", CRATE / "AndroidManifest.xml",
        "-I", newest(sdk / "platforms") / "android.jar", "--debug-mode")
    # stored, so the system maps it straight out of the app
    with zipfile.ZipFile(loose, "a", zipfile.ZIP_STORED) as apk:
        apk.write(library, f"lib/{ABIS[arch]}/{library.name}")
    run(tools / f"zipalign{exe}", "-f", "-P", "16", "4", loose, out)
    loose.unlink()

    if not key.exists():
        keytool = shutil.which("keytool", path=str(Path(os.environ["JAVA_HOME"]) / "bin"))
        run(keytool, "-genkeypair", "-keystore", key, "-storepass", "android", "-alias", "test",
            "-keyalg", "RSA", "-keysize", "2048", "-validity", "10000", "-dname", "CN=Tri-Force-Madness test")
    run(tools / f"apksigner{bat}", "sign", "--ks", key, "--ks-pass", "pass:android", out)
    print(f"{out} ({out.stat().st_size / 2**20:.0f} MB)")


if __name__ == "__main__":
    main()

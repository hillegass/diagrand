#!/usr/bin/env python3
"""Makes Diagrand.app from the window's executable. For a Mac, on a Mac.

    python3 packaging/macos/make_app.py                  # build, bundle, sign for this Mac
    python3 packaging/macos/make_app.py --sign "Developer ID Application: ..."
    python3 packaging/macos/make_app.py --debug --no-build

The application is written to target/app/Diagrand.app (--out says where
else): the executable, an Info.plist, and the icon made from the pictures in
Icon/, beside this script. It is then signed. With no --sign the signature
is ad hoc, which is enough to run on the Mac that made it and on no other;
--sign takes the name of an identity in the keychain (`security
find-identity -v -p codesigning` lists them), and signs with the hardened
runtime, as Apple wants of anything it is to notarize.

--notarize PROFILE sends the signed application to Apple and staples what
comes back, so that it opens on any Mac without a warning. It wants a
"Developer ID Application" identity, and a keychain profile made once with
`xcrun notarytool store-credentials`. It is the only thing here that sends
anything anywhere, and it is never done unless asked for.

Nothing but Python's own library and the tools every Mac has.
"""

import argparse
import json
import plistlib
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
NAME = "Diagrand"
PACKAGE = "diagrand-app"
# The owner's choice (4 December 2026). --identifier gives another.
IDENTIFIER = "org.diagrand.Diagrand"
# The pictures an icon is made of, as `iconutil` names them.
ICON_SIZES = [16, 32, 128, 256, 512]


def run(*command, **options):
    """Runs a tool, stopping with what it said if it fails."""
    print("  " + " ".join(str(part) for part in command))
    done = subprocess.run([str(part) for part in command], **options)
    if done.returncode != 0:
        sys.exit(f"{command[0]} failed, with status {done.returncode}")
    return done


def version():
    """The application's version, as the workspace states it."""
    said = subprocess.run(
        ["cargo", "metadata", "--no-deps", "--format-version", "1"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=True,
    )
    for package in json.loads(said.stdout)["packages"]:
        if package["name"] == PACKAGE:
            return package["version"]
    sys.exit(f"cargo knows no package {PACKAGE}")


def build(profile, universal):
    """Builds the executable and says where it is."""
    flags = ["--release"] if profile == "release" else []
    if not universal:
        run("cargo", "build", "-p", PACKAGE, *flags, cwd=ROOT)
        return ROOT / "target" / profile / PACKAGE
    targets = ["aarch64-apple-darwin", "x86_64-apple-darwin"]
    have = subprocess.run(
        ["rustup", "target", "list", "--installed"], capture_output=True, text=True
    ).stdout.split()
    for target in targets:
        if target not in have:
            sys.exit(f"--universal wants `rustup target add {target}` first")
        run("cargo", "build", "-p", PACKAGE, "--target", target, *flags, cwd=ROOT)
    both = ROOT / "target" / profile / f"{PACKAGE}-universal"
    run(
        "lipo",
        "-create",
        *(ROOT / "target" / target / profile / PACKAGE for target in targets),
        "-output",
        both,
    )
    return both


def built(profile, universal):
    """Where an executable built earlier is."""
    name = f"{PACKAGE}-universal" if universal else PACKAGE
    return ROOT / "target" / profile / name


def icon(pictures, into):
    """Makes the icon file from a folder of pictures at the sizes wanted."""
    with tempfile.TemporaryDirectory() as scratch:
        iconset = Path(scratch) / f"{NAME}.iconset"
        iconset.mkdir()
        for size in ICON_SIZES:
            for name in (f"icon_{size}x{size}.png", f"icon_{size}x{size}@2x.png"):
                picture = pictures / name
                if not picture.is_file():
                    sys.exit(f"the icon wants {picture}")
                shutil.copy(picture, iconset / name)
        run("iconutil", "--convert", "icns", iconset, "--output", into)


def info(identifier, number):
    """What the system is told of the application."""
    return {
        "CFBundleName": NAME,
        "CFBundleDisplayName": NAME,
        "CFBundleExecutable": NAME,
        "CFBundleIdentifier": identifier,
        "CFBundleVersion": number,
        "CFBundleShortVersionString": number,
        "CFBundlePackageType": "APPL",
        "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundleIconFile": NAME,
        "LSApplicationCategoryType": "public.app-category.graphics-design",
        "LSMinimumSystemVersion": "11.0",
        "NSHighResolutionCapable": True,
        "NSPrincipalClass": "NSApplication",
        # No kinds of document are declared yet. A document opened from the
        # Finder does not come as an argument: the system sends the
        # application a message, which Diagrand does not yet hear, so to
        # offer itself for .graffle files would be to open empty for them.
    }


def bundle(executable, out, pictures, identifier):
    """Lays the application out, in place of any that was there."""
    if not executable.is_file():
        sys.exit(f"there is no executable at {executable}: build it, or drop --no-build")
    app = out / f"{NAME}.app"
    if app.exists():
        shutil.rmtree(app)
    contents = app / "Contents"
    (contents / "MacOS").mkdir(parents=True)
    (contents / "Resources").mkdir()
    shutil.copy(executable, contents / "MacOS" / NAME)
    with open(contents / "Info.plist", "wb") as file:
        plistlib.dump(info(identifier, version()), file)
    (contents / "PkgInfo").write_text("APPL????")
    icon(pictures, contents / "Resources" / f"{NAME}.icns")
    return app


def sign(app, identity):
    """Signs the application: ad hoc for `-`, or as an identity in the keychain."""
    command = ["codesign", "--force", "--sign", identity]
    if identity != "-":
        # What Apple wants of an application it is to notarize.
        command += ["--options", "runtime", "--timestamp"]
    run(*command, app)
    run("codesign", "--verify", "--strict", "--verbose=2", app)


def notarize(app, profile):
    """Sends the application to Apple, waits, and staples its answer on."""
    with tempfile.TemporaryDirectory() as scratch:
        packed = Path(scratch) / f"{NAME}.zip"
        run("ditto", "-c", "-k", "--keepParent", app, packed)
        run(
            "xcrun", "notarytool", "submit", packed,
            "--keychain-profile", profile, "--wait",
        )  # fmt: skip
    run("xcrun", "stapler", "staple", app)


def main():
    parser = argparse.ArgumentParser(description=f"Make {NAME}.app from the window's executable.")
    parser.add_argument("--debug", action="store_true", help="bundle the debug build, not the release one")
    parser.add_argument("--no-build", action="store_true", help="bundle the executable that is there already")
    parser.add_argument("--universal", action="store_true", help="for Apple Silicon and Intel both")
    parser.add_argument("--out", type=Path, default=ROOT / "target" / "app", help="the folder the application goes in")
    parser.add_argument("--icon", type=Path, default=Path(__file__).resolve().parent / "Icon", help="the folder of the icon's pictures")
    parser.add_argument("--identifier", default=IDENTIFIER, help=f"the bundle identifier ({IDENTIFIER})")
    parser.add_argument("--sign", default="-", metavar="IDENTITY", help="an identity in the keychain; ad hoc if not given")
    parser.add_argument("--no-sign", action="store_true", help="leave the application unsigned")
    parser.add_argument("--notarize", metavar="PROFILE", help="send it to Apple, with this keychain profile of notarytool's")
    arguments = parser.parse_args()

    if sys.platform != "darwin":
        sys.exit("an application for a Mac is made on a Mac")
    if arguments.notarize and (arguments.no_sign or arguments.sign == "-"):
        sys.exit("--notarize wants --sign with a Developer ID Application identity")

    profile = "debug" if arguments.debug else "release"
    if arguments.no_build:
        executable = built(profile, arguments.universal)
    else:
        executable = build(profile, arguments.universal)
    arguments.out.mkdir(parents=True, exist_ok=True)
    app = bundle(executable, arguments.out, arguments.icon, arguments.identifier)
    if not arguments.no_sign:
        sign(app, arguments.sign)
    if arguments.notarize:
        notarize(app, arguments.notarize)
    print(f"made {app}")


if __name__ == "__main__":
    main()

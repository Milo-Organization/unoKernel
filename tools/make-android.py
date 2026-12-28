"""Builds the classes and resources that Android apps find on the system.

They get packed into programs/assets/android.apk, which the program `android`
contains. Only needed after changes in programs/android. Needs a JDK and the
build tools of the Android SDK (ANDROID_HOME, or where Android Studio puts it).

Apps know resources of the system by their numbers. The tool reads the names and the
numbers of all public ones from the SDK, and gives ours the same.
"""

import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent / "programs"
SOURCE = ROOT / "android"


def newest(folder: str) -> pathlib.Path:
    """The newest version of a part of the SDK."""
    default = pathlib.Path(os.environ.get("LOCALAPPDATA", "")) / "Android" / "Sdk"
    home = pathlib.Path(os.environ.get("ANDROID_HOME", default))
    versions = sorted((home / folder).glob("*"), key=lambda path: [int(part) for part in re.findall(r"\d+", path.name)])
    if not versions:
        sys.exit(f"The Android SDK has no {folder}. Set ANDROID_HOME.")
    return versions[-1]


class Public:
    """The public resources of the SDK."""

    def __init__(self, tools: pathlib.Path) -> None:
        command = [str(tools / "aapt2"), "dump", "resources", str(newest("platforms") / "android.jar")]
        dump = subprocess.run(command, capture_output=True, check=True).stdout.decode("utf8", "replace")
        self.numbers: dict[tuple[str, str], int] = {}
        self.attributes: dict[str, tuple[str, list[tuple[str, str]]]] = {}
        attribute = None
        for line in dump.splitlines():
            if line.startswith("    resource "):
                _, number, name, *rest = line.split()
                kind, name = name.split("/", 1)
                attribute = None
                # Numbers that were only used in previews are in groups of their own.
                if "PUBLIC" in rest and int(number, 16) >> 16 < 0x0140:
                    self.numbers[kind, name] = int(number, 16)
                    attribute = name if kind == "attr" else None
            elif attribute and line.startswith("      () (attr) type="):
                self.attributes[attribute] = (line.split("type=")[1].split()[0], [])
            elif attribute and (choice := re.fullmatch(r" {8}(\w+)\(0x\w+\)=(0x\w+)", line)):
                self.attributes[attribute][1].append((choice[1], choice[2]))

    def names(self, kind: str) -> list[str]:
        return [name for each, name in self.numbers if each == kind]


def own_names() -> set[tuple[str, str]]:
    """The names of all resources in the folder."""
    names = set()
    for path in (SOURCE / "res").rglob("*.xml"):
        kind = path.parent.name.split("-")[0]
        text = path.read_text(encoding="utf8")
        names.update(("id", name) for name in re.findall(r'"@\+(?:android:)?id/(\w+)"', text))
        if kind != "values":
            names.add((kind, path.stem))
            continue
        for tag, name in re.findall(r'<([\w-]+) (?:type="\w+" )?name="([^"]+)"', text):
            names.add(({"string-array": "array", "integer-array": "array"}.get(tag, tag), name))
        names.update((kind, name) for kind, name in re.findall(r'<item type="(\w+)" name="([^"]+)"', text))
    return names


FIXED_COLORS = {
    "white": "#FFFFFFFF",
    "black": "#FF000000",
    "transparent": "#00000000",
    "darker_gray": "#FFAAAAAA",
    "background_dark": "#FF000000",
    "background_light": "#FFFFFFFF",
    "holo_blue_light": "#FF33B5E5",
    "holo_blue_dark": "#FF0099CC",
    "holo_blue_bright": "#FF00DDFF",
    "holo_green_light": "#FF99CC00",
    "holo_green_dark": "#FF669900",
    "holo_red_light": "#FFFF4444",
    "holo_red_dark": "#FFCC0000",
    "holo_orange_light": "#FFFFBB33",
    "holo_orange_dark": "#FFFF8800",
    "holo_purple": "#FFAA66CC",
}


def theme(name: str) -> str:
    """One of the many public themes. Its name says what is special about it."""
    parts = name.split(".")
    shade = "Follow" if "DayNight" in parts else "Light" if "Light" in parts else "Dark"
    is_dialog = "Dialog" in parts or "Panel" in parts
    base = f"Look.{shade}.Alert" if "Alert" in parts else f"Look.{shade}.Dialog" if is_dialog else f"Look.{shade}"
    items = {}
    if "NoActionBar" in parts or "NoTitleBar" in parts or "Panel" in parts:
        items |= {"windowActionBar": "false", "windowNoTitle": "true"}
    if "Fullscreen" in parts:
        items["windowFullscreen"] = "true"
    if "Translucent" in parts or "Wallpaper" in parts or "Panel" in parts:
        items |= {"windowIsTranslucent": "true", "windowBackground": "@color/transparent"}
    if "NoDisplay" in parts:
        items["windowNoDisplay"] = "true"
    if "DarkActionBar" in parts:
        items["actionBarTheme"] = "@style/ThemeOverlay.Material.Dark.ActionBar"
    return style(name, base, items)


def style(name: str, parent: str, items: dict[str, str] | None = None) -> str:
    inside = "".join(f'<item name="{key}">{value}</item>' for key, value in (items or {}).items())
    return f'<style name="{name}" parent="@style/{parent}">{inside}</style>'


def styles(public: Public, own: set[tuple[str, str]]) -> list[str]:
    """Makes the public styles from ours. The one with the most similar name counts."""
    ours = {name for kind, name in own if kind == "style" and name.startswith("Look.")}
    lines = []
    for name in public.names("style"):
        if ("style", name) in own:
            continue
        if name.split(".")[0] == "Theme":
            lines.append(theme(name))
            continue
        words = [word for word in name.split(".") if word not in ("Holo", "DeviceDefault", "Material", "Light", "Inverse")]
        while ".".join(["Look", *words]) not in ours and len(words) > 1:
            words.pop()
        parent = ".".join(["Look", *words])
        lines.append(style(name, parent if parent in ours else "Look.Nothing"))
    return lines


def pictures(public: Public, own: set[tuple[str, str]]) -> list[str]:
    """Gives the public pictures one of ours."""
    choices = [line.split() for line in (SOURCE / "pictures.txt").read_text(encoding="utf8").splitlines() if line and not line.startswith("#")]
    lines = []
    for name in public.names("drawable"):
        if ("drawable", name) not in own:
            picture = next(picture for start, picture in choices if re.match(start, name))
            lines.append(f'<drawable name="{name}">@drawable/{picture}</drawable>')
    return lines


def write_resources(folder: pathlib.Path, public: Public) -> None:
    """Writes the resources that follow from the names of the public ones."""
    own = own_names()
    lines = []
    for name, (formats, choices) in public.attributes.items():
        tag = "flag" if "flags" in formats else "enum"
        kinds = "|".join(each for each in formats.split("|") if each not in ("flags", "enum", "any"))
        inside = "".join(f'<{tag} name="{choice}" value="{value}" />' for choice, value in choices)
        lines.append(f'<attr name="{name}"' + (f' format="{kinds}"' if kinds else "") + f">{inside}</attr>")
    for name in public.names("color"):
        if ("color", name) not in own:
            lines.append(f'<color name="{name}">{FIXED_COLORS.get(name, "#FF808080")}</color>')
    lines += [f'<item type="id" name="{name}" />' for name in public.names("id") if ("id", name) not in own]
    lines += styles(public, own)
    lines += pictures(public, own)
    made = own | {("attr", name) for name in public.attributes}
    made |= {(kind, name) for kind in ("color", "id", "style", "drawable") for name in public.names(kind)}
    for (kind, name), number in public.numbers.items():
        if (kind, name) in made:
            lines.append(f'<public type="{kind}" name="{name}" id="{number:#010x}" />')
    (folder / "values").mkdir(parents=True)
    # The classes only get the numbers of resources that are named here.
    lines += [f'<java-symbol type="{kind}" name="{name}" />' for kind, name in sorted(own) if kind != "item" and (kind, name) not in public.numbers]
    text = "\n".join(['<?xml version="1.0" encoding="utf-8"?>', "<resources>", *lines, "</resources>", ""])
    (folder / "values" / "public.xml").write_text(text, encoding="utf8")


def write_errors(folder: pathlib.Path) -> None:
    """Writes the classes of errors that are only a name."""
    for line in (SOURCE / "errors.txt").read_text(encoding="utf8").splitlines():
        if not line or line.startswith("#"):
            continue
        name, parent = line.split()
        package, short = name.rsplit(".", 1)
        special = {
            "StringIndexOutOfBoundsException": "String index out of range: ",
            "ArrayIndexOutOfBoundsException": "Array index out of range: ",
            "IndexOutOfBoundsException": "Index out of range: ",
        }.get(short)
        more = f"\n    public {short}(int index) {{\n        super(\"{special}\" + index);\n    }}\n" if special else ""
        if short == "AssertionError":
            more = f"\n    public {short}(Object message) {{\n        super(String.valueOf(message));\n    }}\n"
        text = f"""package {package};

public class {short} extends {parent} {{
    public {short}() {{
    }}

    public {short}(String message) {{
        super(message);
    }}

    public {short}(String message, Throwable cause) {{
        super(message, cause);
    }}

    public {short}(Throwable cause) {{
        super(cause);
    }}
{more}}}
"""
        path = folder / package.replace(".", "/") / f"{short}.java"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf8", newline="")


def run(*command: object) -> None:
    result = subprocess.run([str(part) for part in command])
    if result.returncode:
        sys.exit(f"{command[0]} did not work")


def compile_classes(work: pathlib.Path, tools: pathlib.Path) -> bytes:
    """Compiles the Java files to one file for the runtime."""
    write_errors(work / "errors")
    sources = [str(path).replace("\\", "/") for folder in (SOURCE / "java", work / "errors", work / "numbers") for path in sorted(folder.rglob("*.java"))]
    (work / "sources.txt").write_text("\n".join(f'"{path}"' for path in sources), encoding="utf8")
    (work / "nothing").mkdir()
    (work / "classes").mkdir()
    run("javac", "-source", "8", "-target", "8", "-encoding", "utf8", "-nowarn", "-Xlint:none", "-Xmaxerrs", "400", "-proc:none", "-g:source,lines", "-bootclasspath", work / "nothing", "-extdirs", "", "-d", work / "classes", f"@{work / 'sources.txt'}")
    with zipfile.ZipFile(work / "classes.jar", "w") as jar:
        for path in sorted((work / "classes").rglob("*.class")):
            # The numbers of resources are already in the code.
            if not re.match(r"R(\$|\.)", path.name):
                jar.write(path, path.relative_to(work / "classes").as_posix())
    run("java", "-cp", tools / "lib" / "d8.jar", "com.android.tools.r8.D8", "--release", "--min-api", "28", "--output", work, work / "classes.jar")
    return (work / "classes.dex").read_bytes()


def pack_resources(work: pathlib.Path, tools: pathlib.Path) -> dict[str, bytes]:
    """Packs the themes, styles and pictures, and writes their numbers as Java classes."""
    write_resources(work / "res", Public(tools))
    packed = []
    for place, folder in enumerate((SOURCE / "res", work / "res")):
        packed.append(work / f"res{place}.zip")
        run(tools / "aapt2", "compile", "--dir", folder, "-o", packed[-1])
    run(tools / "aapt2", "link", "-x", "--min-sdk-version", "35", "--java", work / "numbers", "--private-symbols", "uno", "--manifest", SOURCE / "AndroidManifest.xml", "-o", work / "res.apk", *packed)
    with zipfile.ZipFile(work / "res.apk") as result:
        return {name: result.read(name) for name in result.namelist()}


def main() -> None:
    tools = newest("build-tools")
    work = pathlib.Path(tempfile.mkdtemp())
    try:
        files = pack_resources(work, tools)
        files["classes.dex"] = compile_classes(work, tools)
        target = ROOT / "assets" / "android.apk"
        with zipfile.ZipFile(target, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as packed:
            for name in sorted(files):
                packed.writestr(zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0)), files[name], zipfile.ZIP_DEFLATED, 9)
        print(f"{target}: {target.stat().st_size} bytes, classes {len(files['classes.dex'])} bytes")
    finally:
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    main()

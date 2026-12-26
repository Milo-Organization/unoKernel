#!/usr/bin/env python3
"""Makes `assets/fonts/letters.bin`: the letters of many languages, for all programs.

The fonts in the library only have what English and its neighbours need. The kernel
loads this file once at the start, and every program can look into it. Like
`make-fonts.py`, this only needs the standard library.

    python tools/make-letters.py folder/with/the/fonts

The file (all numbers little endian):
    b"ULET", the length of all of it, 6 offsets of sections (all u32)
    The sections are for regular, medium, bold, mono and bold mono text, and the last
    one has everything that comes in a single weight.
A section:
    units per em, glyph count n (both u32)
    n characters (u32), in order
    n glyphs: offset of the outline (u32), its length, advance (both u16), x_min,
    y_min, x_max, y_max (all i16)
    the outlines, as in the other fonts
"""

import importlib.util
import struct
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("make_fonts", HERE / "make-fonts.py")
fonts = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fonts)

# Curves can be this far from where they should be, in thousandths of the size.
CLOSE_ENOUGH = 2


def span(*ranges):
    return [code for first, last in ranges for code in range(first, last + 1)]


LATIN = span((0x100, 0x24F), (0x259, 0x259), (0x2C6, 0x2DD), (0x300, 0x36F), (0x1E00, 0x1EFF),
             (0x2010, 0x205E), (0x2070, 0x209C), (0x20A0, 0x20BF), (0x2100, 0x215F))
GREEK_AND_CYRILLIC = span((0x370, 0x3FF), (0x400, 0x52F), (0x1F00, 0x1FFF))
SIGNS = span((0x2010, 0x205E), (0x2070, 0x209C), (0x20A0, 0x20BF), (0x2100, 0x27BF),
             (0x2900, 0x297F), (0x2B00, 0x2BFF), (0xFB00, 0xFB06), (0xFFFC, 0xFFFD),
             (0x1F100, 0x1F1FF), (0x1F300, 0x1F6FF), (0x1F780, 0x1F7FF), (0x1F900, 0x1F9FF))
HEBREW = span((0x591, 0x5F4), (0xFB1D, 0xFB4F))
ARABIC = span((0x600, 0x6FF), (0xFB50, 0xFBFF), (0xFC5E, 0xFC63), (0xFDF2, 0xFDFD), (0xFE70, 0xFEFC))
EAST = span((0x3000, 0x30FF), (0x3105, 0x312F), (0x3131, 0x318E), (0x31F0, 0x31FF),
            (0x3200, 0x33FF), (0xAC00, 0xD7A3), (0xFE30, 0xFE4F), (0xFF01, 0xFFEE))
STANDARDS = ("gb2312", "big5", "shift_jis", "euc_kr")


def is_common(code):
    """Is this one of the Chinese characters that a country has in its standard?"""
    for standard in STANDARDS:
        try:
            chr(code).encode(standard)
            return True
        except UnicodeError:
            pass
    return False


# ---------------------------------------------------------------- CFF outlines

class Collection:
    """One font in a file with many, with outlines made of cubic curves."""

    def __init__(self, path, name):
        self.data = data = Path(path).read_bytes()
        assert data[:4] == b"ttcf"
        for i in range(self.u32(8)):
            start = self.u32(12 + 4 * i)
            self.tables = {}
            for k in range(self.u16(start + 4)):
                tag, _, offset, length = struct.unpack_from(">4sIII", data, start + 12 + 16 * k)
                self.tables[tag.decode("latin1")] = (offset, length)
            if self.name() == name:
                break
        else:
            raise SystemExit(f"{path} has no {name}")
        self.units = self.u16(self.tables["head"][0] + 18)
        self.cmap = self.read_cmap()
        self.metric_count = self.u16(self.tables["hhea"][0] + 34)
        self.read_cff()

    u16 = fonts.Font.u16
    i16 = fonts.Font.i16
    u32 = fonts.Font.u32
    small_cmap = fonts.Font.read_cmap

    def name(self):
        at = self.tables["name"][0]
        texts = at + self.u16(at + 4)
        for i in range(self.u16(at + 2)):
            platform, _, language, kind, length, offset = struct.unpack_from(">6H", self.data, at + 6 + 12 * i)
            if (platform, language, kind) == (3, 0x409, 4):
                return self.data[texts + offset:texts + offset + length].decode("utf-16-be")

    def read_cmap(self):
        return self.small_cmap()

    def index(self, at):
        """The parts of a list, and where it ends."""
        count = self.u16(at)
        if count == 0:
            return [], at + 2
        size = self.data[at + 2]
        offsets = [int.from_bytes(self.data[at + 3 + size * i:at + 3 + size * (i + 1)], "big")
                   for i in range(count + 1)]
        base = at + 2 + size * (count + 1)
        return [(base + a, base + b) for a, b in zip(offsets, offsets[1:])], base + offsets[-1]

    def dictionary(self, start, end):
        data, at, values, result = self.data, start, [], {}
        while at < end:
            b = data[at]
            at += 1
            if b <= 21:
                if b == 12:
                    b = 1200 + data[at]
                    at += 1
                result[b] = values
                values = []
            elif b == 28:
                values.append(self.i16(at))
                at += 2
            elif b == 29:
                values.append(struct.unpack_from(">i", data, at)[0])
                at += 4
            elif b == 30:
                while data[at] & 15 != 15 and data[at] >> 4 != 15:
                    at += 1
                at += 1
                values.append(0)
            elif b <= 246:
                values.append(b - 139)
            elif b <= 250:
                values.append((b - 247) * 256 + data[at] + 108)
                at += 1
            else:
                values.append(-(b - 251) * 256 - data[at] - 108)
                at += 1
        return result

    def read_cff(self):
        cff = self.tables["CFF "][0]
        _, at = self.index(cff + self.data[cff + 2])
        tops, at = self.index(at)
        _, at = self.index(at)
        self.shared, _ = self.index(at)
        top = self.dictionary(*tops[0])
        self.programs, _ = self.index(cff + top[17][0])
        self.parts = []
        for place in self.index(cff + top[1236][0])[0]:
            size, offset = self.dictionary(*place)[18]
            private = self.dictionary(cff + offset, cff + offset + size)
            own = self.index(cff + offset + private[19][0])[0] if 19 in private else []
            self.parts.append(own)
        select = cff + top[1237][0]
        if self.data[select] == 0:
            self.part_of = list(self.data[select + 1:select + 1 + len(self.programs)])
        else:
            assert self.data[select] == 3
            self.part_of = []
            for i in range(self.u16(select + 1)):
                first, part, after = struct.unpack_from(">HBH", self.data, select + 3 + 3 * i)
                self.part_of += [part] * (after - first)

    def advance(self, glyph):
        return self.u16(self.tables["hmtx"][0] + 4 * min(glyph, self.metric_count - 1))

    def curves(self, glyph):
        """Runs the little program that draws a glyph. Returns the contours, which are
        a start and then curves of three points, or lines of one."""
        data, own, shared = self.data, self.parts[self.part_of[glyph]], self.shared
        contours, stack = [], []
        x = y = stems = 0
        is_first = True

        def bias(parts):
            return 107 if len(parts) < 1240 else 1131 if len(parts) < 33900 else 32768

        def move(dx, dy):
            nonlocal x, y
            x, y = x + dx, y + dy
            contours.append([(x, y)])

        def line(dx, dy):
            nonlocal x, y
            x, y = x + dx, y + dy
            contours[-1].append(((x, y),))

        def curve(a, b, c, d, e, f):
            nonlocal x, y
            p = (x + a, y + b)
            q = (p[0] + c, p[1] + d)
            x, y = q[0] + e, q[1] + f
            contours[-1].append((p, q, (x, y)))

        def run(at, end):
            nonlocal stems, is_first
            while at < end:
                b = data[at]
                at += 1
                if b >= 32 or b == 28:
                    if b == 28:
                        stack.append(self.i16(at))
                        at += 2
                    elif b <= 246:
                        stack.append(b - 139)
                    elif b <= 250:
                        stack.append((b - 247) * 256 + data[at] + 108)
                        at += 1
                    elif b <= 254:
                        stack.append(-(b - 251) * 256 - data[at] - 108)
                        at += 1
                    else:
                        stack.append(struct.unpack_from(">i", data, at)[0] / 65536)
                        at += 4
                    continue
                if b == 10 or b == 29:
                    parts = own if b == 10 else shared
                    if run(*parts[int(stack.pop()) + bias(parts)]):
                        return True
                    continue
                if b == 11:
                    return False
                # The first of these can have the width before its numbers.
                usual = {21: 2, 4: 1, 22: 1, 14: 0}.get(b)
                if is_first:
                    if usual is not None and len(stack) > usual or usual is None and len(stack) % 2:
                        stack.pop(0)
                    is_first = False
                s = stack[:]
                stack.clear()
                if b == 14:
                    return True
                if b in (1, 3, 18, 23):
                    stems += len(s) // 2
                elif b in (19, 20):
                    stems += len(s) // 2
                    at += (stems + 7) // 8
                elif b == 21:
                    move(*s)
                elif b == 22:
                    move(s[0], 0)
                elif b == 4:
                    move(0, s[0])
                elif b == 5:
                    for i in range(0, len(s), 2):
                        line(s[i], s[i + 1])
                elif b in (6, 7):
                    for i, value in enumerate(s):
                        line(value, 0) if (b == 6) == (i % 2 == 0) else line(0, value)
                elif b in (8, 24):
                    last = len(s) - (2 if b == 24 else 0)
                    for i in range(0, last, 6):
                        curve(*s[i:i + 6])
                    if b == 24:
                        line(*s[last:])
                elif b == 25:
                    for i in range(0, len(s) - 6, 2):
                        line(s[i], s[i + 1])
                    curve(*s[-6:])
                elif b in (26, 27):
                    extra = s.pop(0) if len(s) % 4 else 0
                    for i in range(0, len(s), 4):
                        p, q, r, t = s[i:i + 4]
                        curve(extra, p, q, r, 0, t) if b == 26 else curve(p, extra, q, r, t, 0)
                        extra = 0
                elif b in (30, 31):
                    is_flat = b == 31
                    for i in range(0, len(s) - 3, 4):
                        p, q, r, t = s[i:i + 4]
                        extra = s[-1] if len(s) - i == 5 else 0
                        curve(p, 0, q, r, extra, t) if is_flat else curve(0, p, q, r, t, extra)
                        is_flat = not is_flat
                elif b == 12:
                    b = data[at]
                    at += 1
                    if b == 35:
                        curve(*s[:6])
                        curve(*s[6:12])
                    elif b == 34:
                        curve(s[0], 0, s[1], s[2], s[3], 0)
                        curve(s[4], 0, s[5], -s[2], s[6], 0)
                    elif b == 36:
                        curve(s[0], s[1], s[2], s[3], s[4], 0)
                        curve(s[5], 0, s[6], s[7], s[8], -(s[1] + s[3] + s[7]))
                    elif b == 37:
                        dx, dy = sum(s[0:10:2]), sum(s[1:10:2])
                        end = (s[10], -dy) if abs(dx) > abs(dy) else (-dx, s[10])
                        curve(*s[:6])
                        curve(*s[6:10], *end)
                    else:
                        raise SystemExit(f"cannot run 12 {b}")
                else:
                    raise SystemExit(f"cannot run {b}")
            return False

        run(*self.programs[glyph])
        return contours

    def glyph(self, glyph):
        """The same as `Instance.glyph`, with quadratic curves."""
        result = []
        limit = CLOSE_ENOUGH * self.units / 1000
        for start, *steps in self.curves(glyph):
            contour = [(*start, True)]
            here = start
            for step in steps:
                if len(step) == 1:
                    here = step[0]
                    contour.append((*here, True))
                    continue
                a, b = step[0], step[1]
                off = max(abs(here[i] - 3 * a[i] + 3 * b[i] - step[2][i]) for i in (0, 1)) * 0.0482
                pieces = 1
                while off / pieces ** 3 > limit:
                    pieces += 1
                for control, end in fonts.cubic_to_quadratics(here, *step, pieces=pieces):
                    contour.append((*control, False))
                    contour.append((*end, True))
                here = step[2]
            if len(contour) > 1 and contour[-1][:2] == contour[0][:2] and contour[-1][2]:
                contour.pop()
            result.append(contour)
        return result, self.advance(glyph)


# ---------------------------------------------------------------- Output

def source(path, **values):
    font = fonts.Font(path)
    return font.cmap, fonts.Instance(font, values), font.units


def section(units, *parts):
    """Makes one section. The first part that has a character wins."""
    found = {}
    for (cmap, instance, own_units), codes in parts:
        scale = units / own_units
        for code in codes:
            if code in found or code not in cmap:
                continue
            contours, advance = instance.glyph(cmap[code])
            contours = [fonts.tidy([(x * scale, y * scale, on) for x, y, on in c]) for c in contours]
            found[code] = [c for c in contours if c], round(advance * scale)
    records, outlines = bytearray(), bytearray()
    for code in sorted(found):
        contours, advance = found[code]
        data = fonts.encode(contours)
        records += struct.pack("<IHH4h", len(outlines), len(data), advance, *fonts.bounds(contours))
        outlines += data
    head = struct.pack("<II", units, len(found)) + struct.pack(f"<{len(found)}I", *sorted(found))
    print(f"{len(found)} characters, {len(head) + len(records) + len(outlines)} bytes")
    return head + records + outlines


def main():
    sys.setrecursionlimit(10000)
    folder = Path(sys.argv[1])
    sections = []
    for kind, weight, size in (("Regular", 400, 18), ("Medium", 500, 18), ("Bold", 700, 32)):
        sans = source(folder / "GoogleSansFlex.ttf", wght=weight, opsz=size, ROND=100)
        other = source(folder / f"Roboto-{kind}.ttf")
        sections.append(section(1000, (sans, LATIN), (other, LATIN + GREEK_AND_CYRILLIC)))
    for kind in ("Regular", "Bold"):
        mono = source(folder / f"JetBrainsMono-{kind}.ttf")
        sections.append(section(1000, (mono, LATIN + GREEK_AND_CYRILLIC + SIGNS)))
    east = Collection(folder / "NotoSansCJK-Regular.ttc", "Noto Sans CJK SC Regular")
    east = (east.cmap, east, east.units)
    chinese = [code for code in range(0x4E00, 0xA000) if is_common(code)]
    sections.append(section(
        512,
        (source(folder / "NotoSansHebrew-Regular.ttf"), HEBREW),
        (source(folder / "NotoSansArabic-Regular.ttf"), ARABIC),
        (source(folder / "NotoSansThaiUI-Regular.ttf"), span((0xE00, 0xE7F))),
        (source(folder / "NotoSansArmenian-Regular.ttf"), span((0x530, 0x58F))),
        (source(folder / "NotoSansGeorgian-Regular.ttf"), span((0x10A0, 0x10FF))),
        (source(folder / "NotoSansSymbols2-Regular.ttf"), SIGNS),
        (source(folder / "NotoSansSymbols-Regular-Subsetted.ttf"), SIGNS),
        (east, EAST + chinese + SIGNS)))

    offsets, at = [], 8 + 4 * len(sections)
    for data in sections:
        offsets.append(at)
        at += len(data)
    head = b"ULET" + struct.pack(f"<I{len(sections)}I", at, *offsets)
    path = fonts.ROOT / "assets/fonts/letters.bin"
    path.write_bytes(head + b"".join(sections))
    print(f"{path}: {at} bytes")


if __name__ == "__main__":
    main()

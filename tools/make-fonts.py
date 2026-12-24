#!/usr/bin/env python3
"""Makes the fonts and icons that the library includes.

It reads TrueType files, takes fixed weights out of the variable one, and keeps
only the characters that are needed, in a small format of its own. It also turns
Android vector drawings into the same kind of outlines, and draws a few more
icons. It only needs the standard library.

    python tools/make-fonts.py --sans GoogleSansFlex.ttf \
        --mono JetBrainsMono-Regular.ttf --mono-bold JetBrainsMono-Bold.ttf \
        --drawables folder/with/the/ms_xml/files

Outlines are contours of points. A point is on the outline, or it is the control
point of a quadratic curve. Between two control points there is a point on the
outline that is left out. Every point is a byte of flags, then how far it is from
the point before: bit 0 is set for a point on the outline, bit 1 for the last one
of a contour, bits 2-3 and 4-5 say how x and y are stored (0: no change,
1: one byte, 2: two bytes).

A font file (all numbers little endian):
    b"UFNT", units per em, ascent, descent, cap height, glyph count n,
    kerning pair count (all u16)
    n characters (u16), in order
    n + 2 glyphs: offset of the outline, advance, x_min, y_min, x_max, y_max.
    Glyph n is the box for unknown characters, and the last one only marks the end.
    if there are pairs: 96 u16, where the pairs of each ASCII character start,
    then for each pair: the second character (u8) and half the adjustment (i8)
    the outlines, with y going up

The icon file:
    b"UICN", icon count n, n + 1 offsets (u16), the outlines on a grid of 960,
    with y going down
"""

import argparse
import math
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

CHARACTERS = (
    list(range(0x20, 0x7F))
    + list(range(0xA0, 0x100))
    + sorted(map(ord, "–—‘’“”•…€−←↑→↓✓·"))
)
CHARACTERS = sorted(set(CHARACTERS))
# Kerning smaller than this, in thousandths of the size, is not worth its bytes.
SMALLEST_KERNING = 16


# ---------------------------------------------------------------- TrueType

class Font:
    def __init__(self, path):
        self.data = data = Path(path).read_bytes()
        count = self.u16(4)
        self.tables = {}
        for i in range(count):
            tag, _, offset, length = struct.unpack_from(">4sIII", data, 12 + 16 * i)
            self.tables[tag.decode("latin1")] = (offset, length)
        head = self.tables["head"][0]
        self.units = self.u16(head + 18)
        long_offsets = self.i16(head + 50) == 1
        self.glyph_count = self.u16(self.tables["maxp"][0] + 4)
        loca = self.tables["loca"][0]
        if long_offsets:
            self.loca = [self.u32(loca + 4 * i) for i in range(self.glyph_count + 1)]
        else:
            self.loca = [2 * self.u16(loca + 2 * i) for i in range(self.glyph_count + 1)]
        hhea = self.tables["hhea"][0]
        self.ascent = self.i16(hhea + 4)
        self.descent = -self.i16(hhea + 6)
        metric_count = self.u16(hhea + 34)
        hmtx = self.tables["hmtx"][0]
        self.metrics = []
        for i in range(self.glyph_count):
            if i < metric_count:
                self.metrics.append((self.u16(hmtx + 4 * i), self.i16(hmtx + 4 * i + 2)))
            else:
                bearing = self.i16(hmtx + 4 * metric_count + 2 * (i - metric_count))
                self.metrics.append((self.metrics[metric_count - 1][0], bearing))
        os2 = self.tables["OS/2"][0]
        self.cap_height = self.i16(os2 + 88)
        self.cmap = self.read_cmap()
        self.axes = self.read_axes()

    def u16(self, at):
        return struct.unpack_from(">H", self.data, at)[0]

    def i16(self, at):
        return struct.unpack_from(">h", self.data, at)[0]

    def u32(self, at):
        return struct.unpack_from(">I", self.data, at)[0]

    def read_cmap(self):
        cmap = self.tables["cmap"][0]
        best = None
        for i in range(self.u16(cmap + 2)):
            platform, encoding, offset = struct.unpack_from(">HHI", self.data, cmap + 4 + 8 * i)
            if platform == 3 and encoding in (1, 10) or platform == 0:
                kind = self.u16(cmap + offset)
                if kind in (4, 12) and (best is None or kind > best[0]):
                    best = (kind, cmap + offset)
        kind, table = best
        mapping = {}
        if kind == 12:
            for i in range(self.u32(table + 12)):
                start, end, glyph = struct.unpack_from(">III", self.data, table + 16 + 12 * i)
                for code in range(start, min(end, 0xFFFF) + 1):
                    mapping[code] = glyph + code - start
            return mapping
        segments = self.u16(table + 6) // 2
        ends = table + 14
        starts = ends + 2 * segments + 2
        deltas = starts + 2 * segments
        ranges = deltas + 2 * segments
        for i in range(segments):
            start, end = self.u16(starts + 2 * i), self.u16(ends + 2 * i)
            delta, offset = self.u16(deltas + 2 * i), self.u16(ranges + 2 * i)
            for code in range(start, min(end, 0xFFFE) + 1):
                if offset == 0:
                    glyph = (code + delta) & 0xFFFF
                else:
                    glyph = self.u16(ranges + 2 * i + offset + 2 * (code - start))
                    if glyph:
                        glyph = (glyph + delta) & 0xFFFF
                if glyph:
                    mapping[code] = glyph
        return mapping

    def read_axes(self):
        if "fvar" not in self.tables:
            return []
        fvar = self.tables["fvar"][0]
        offset, count, size = self.u16(fvar + 4), self.u16(fvar + 8), self.u16(fvar + 10)
        axes = []
        for i in range(count):
            tag, low, default, high = struct.unpack_from(">4siii", self.data, fvar + offset + i * size)
            axes.append((tag.decode(), low / 65536, default / 65536, high / 65536))
        return axes

    def normalize(self, values):
        """Turns axis values into the -1..1 scale that the variation data uses."""
        result = []
        for tag, low, default, high in self.axes:
            value = min(max(values.get(tag, default), low), high)
            if value < default:
                value = (value - default) / (default - low)
            elif value > default:
                value = (value - default) / (high - default)
            else:
                value = 0.0
            result.append(value)
        if "avar" in self.tables:
            at = self.tables["avar"][0] + 8
            for i in range(len(self.axes)):
                count = self.u16(at)
                pairs = [(self.i16(at + 2 + 4 * k) / 16384, self.i16(at + 4 + 4 * k) / 16384)
                         for k in range(count)]
                at += 2 + 4 * count
                for (from_a, to_a), (from_b, to_b) in zip(pairs, pairs[1:]):
                    if from_a <= result[i] <= from_b and from_b > from_a:
                        result[i] = to_a + (to_b - to_a) * (result[i] - from_a) / (from_b - from_a)
                        break
        return [round(v * 16384) / 16384 for v in result]


def tuple_scalar(coordinates, peak, start, end):
    """How much a variation counts at a place in the design space."""
    scalar = 1.0
    for i, value in enumerate(coordinates):
        top = peak[i]
        if top == 0:
            continue
        if start is None:
            if value == 0 or value < min(0, top) or value > max(0, top):
                return 0.0
            scalar *= value / top
        else:
            low, high = start[i], end[i]
            if low > top or top > high or (low < 0 < high):
                continue
            if value == top:
                continue
            if value <= low or value >= high:
                return 0.0
            if value < top:
                scalar *= (value - low) / (top - low)
            else:
                scalar *= (high - value) / (high - top)
    return scalar


def packed_points(data, at):
    count = data[at]
    at += 1
    if count == 0:
        return None, at
    if count & 0x80:
        count = (count & 0x7F) << 8 | data[at]
        at += 1
    points = []
    number = 0
    while len(points) < count:
        control = data[at]
        at += 1
        for _ in range((control & 0x7F) + 1):
            if control & 0x80:
                number += struct.unpack_from(">H", data, at)[0]
                at += 2
            else:
                number += data[at]
                at += 1
            points.append(number)
    return points, at


def packed_deltas(data, at, count):
    deltas = []
    while len(deltas) < count:
        control = data[at]
        at += 1
        run = (control & 0x3F) + 1
        kind = control & 0xC0
        if kind == 0x80:
            deltas += [0] * run
            continue
        letter, size = {0x00: ("b", 1), 0x40: ("h", 2), 0xC0: ("i", 4)}[kind]
        deltas += struct.unpack_from(">%d%s" % (run, letter), data, at)
        at += run * size
    return deltas, at


def interpolate_untouched(points, ends, moved):
    """Gives points without a delta one that follows their neighbours (IUP)."""
    result = [moved.get(i, (0.0, 0.0)) for i in range(len(points))]
    start = 0
    for end in ends:
        contour = list(range(start, end + 1))
        start = end + 1
        touched = [i for i in contour if i in moved]
        if not touched or len(touched) == len(contour):
            continue
        for k, first in enumerate(touched):
            second = touched[(k + 1) % len(touched)]
            i = first
            while True:
                i = contour[0] if i == contour[-1] else i + 1
                if i == second or i in moved:
                    break
                delta = []
                for axis in (0, 1):
                    here = points[i][axis]
                    a, b = points[first][axis], points[second][axis]
                    da, db = moved[first][axis], moved[second][axis]
                    if a > b:
                        a, b, da, db = b, a, db, da
                    if a == b:
                        delta.append(da if da == db else 0.0)
                    elif here <= a:
                        delta.append(da)
                    elif here >= b:
                        delta.append(db)
                    else:
                        delta.append(da + (db - da) * (here - a) / (b - a))
                result[i] = tuple(delta)
    return result


class Instance:
    """One font at fixed axis values."""

    def __init__(self, font, values):
        self.font = font
        self.coordinates = font.normalize(values)
        self.cache = {}

    def variations(self, glyph, points, ends):
        """The summed deltas of all points, the four phantom points included."""
        font = self.font
        total = [[0.0, 0.0] for _ in points]
        if "gvar" not in font.tables or not any(self.coordinates):
            return total
        data = font.data
        gvar = font.tables["gvar"][0]
        axis_count, shared_count = font.u16(gvar + 4), font.u16(gvar + 6)
        shared = gvar + font.u32(gvar + 8)
        flags = font.u16(gvar + 14)
        array = gvar + font.u32(gvar + 16)
        if flags & 1:
            first, last = font.u32(gvar + 20 + 4 * glyph), font.u32(gvar + 24 + 4 * glyph)
        else:
            first, last = 2 * font.u16(gvar + 20 + 2 * glyph), 2 * font.u16(gvar + 22 + 2 * glyph)
        if first == last:
            return total
        base = array + first
        tuple_count, data_offset = font.u16(base), font.u16(base + 2)
        header = base + 4
        at = base + data_offset
        shared_points = None
        if tuple_count & 0x8000:
            shared_points, at = packed_points(data, at)

        def axes(where):
            return [font.i16(where + 2 * i) / 16384 for i in range(axis_count)]

        for _ in range(tuple_count & 0x0FFF):
            size, index = font.u16(header), font.u16(header + 2)
            header += 4
            if index & 0x8000:
                peak = axes(header)
                header += 2 * axis_count
            else:
                assert (index & 0x0FFF) < shared_count
                peak = axes(shared + 2 * axis_count * (index & 0x0FFF))
            start = end = None
            if index & 0x4000:
                start, end = axes(header), axes(header + 2 * axis_count)
                header += 4 * axis_count
            scalar = tuple_scalar(self.coordinates, peak, start, end)
            if scalar:
                here = at
                numbers = shared_points
                if index & 0x2000:
                    numbers, here = packed_points(data, here)
                count = len(points) if numbers is None else len(numbers)
                xs, here = packed_deltas(data, here, count)
                ys, here = packed_deltas(data, here, count)
                if numbers is None:
                    deltas = list(zip(xs, ys))
                else:
                    moved = {n: (x, y) for n, x, y in zip(numbers, xs, ys) if n < len(points)}
                    deltas = interpolate_untouched(points, ends, moved)
                for i, (x, y) in enumerate(deltas):
                    total[i][0] += x * scalar
                    total[i][1] += y * scalar
            at += size
        return total

    def glyph(self, glyph):
        """The contours [(x, y, on)] and the advance of a glyph, in font units."""
        if glyph in self.cache:
            return self.cache[glyph]
        font = self.font
        start, end = font.loca[glyph], font.loca[glyph + 1]
        advance, bearing = font.metrics[glyph]
        at = font.tables["glyf"][0] + start
        contour_count = font.i16(at) if end > start else 0
        x_min = font.i16(at + 2) if end > start else 0
        origin = x_min - bearing
        phantoms = [(origin, 0), (origin + advance, 0), (0, 0), (0, 0)]
        data = font.data
        contours = []
        if contour_count >= 0:
            points, ons, ends = [], [], []
            if contour_count:
                ends = [font.u16(at + 10 + 2 * i) for i in range(contour_count)]
                count = ends[-1] + 1
                here = at + 10 + 2 * contour_count
                here += 2 + font.u16(here)
                flags = []
                while len(flags) < count:
                    flag = data[here]
                    here += 1
                    flags.append(flag)
                    if flag & 8:
                        flags += [flag] * data[here]
                        here += 1
                axes = []
                for short, same in ((2, 16), (4, 32)):
                    value, values = 0, []
                    for flag in flags:
                        if flag & short:
                            value += data[here] if flag & same else -data[here]
                            here += 1
                        elif not flag & same:
                            value += font.i16(here)
                            here += 2
                        values.append(value)
                    axes.append(values)
                points = list(zip(*axes))
                ons = [bool(flag & 1) for flag in flags]
            points += phantoms
            deltas = self.variations(glyph, points, ends)
            moved = [(x + dx, y + dy) for (x, y), (dx, dy) in zip(points, deltas)]
            first = 0
            for last in ends:
                contours.append([(moved[i][0], moved[i][1], ons[i]) for i in range(first, last + 1)])
                first = last + 1
            new_phantoms = moved[-4:]
        else:
            parts = []
            here = at + 10
            while True:
                flags, child = font.u16(here), font.u16(here + 2)
                here += 4
                if flags & 1:
                    dx, dy = font.i16(here), font.i16(here + 2)
                    here += 4
                else:
                    dx, dy = struct.unpack_from(">bb", data, here)
                    here += 2
                assert flags & 2, "components placed by points are not supported"
                matrix = (1, 0, 0, 1)
                if flags & 8:
                    scale = font.i16(here) / 16384
                    matrix = (scale, 0, 0, scale)
                    here += 2
                elif flags & 0x40:
                    matrix = (font.i16(here) / 16384, 0, 0, font.i16(here + 2) / 16384)
                    here += 4
                elif flags & 0x80:
                    matrix = tuple(font.i16(here + 2 * i) / 16384 for i in range(4))
                    here += 8
                parts.append((child, dx, dy, matrix, flags))
                if not flags & 0x20:
                    break
            points = [(p[1], p[2]) for p in parts] + phantoms
            deltas = self.variations(glyph, points, [])
            new_phantoms = [(x + dx, y + dy) for (x, y), (dx, dy) in zip(points[-4:], deltas[-4:])]
            metrics_from = None
            for (child, dx, dy, (a, b, c, d), flags), (more_x, more_y) in zip(parts, deltas):
                child_contours, child_advance = self.glyph(child)
                if flags & 0x200:
                    metrics_from = child_advance
                for contour in child_contours:
                    contours.append([(a * x + c * y + dx + more_x, b * x + d * y + dy + more_y, on)
                                     for x, y, on in contour])
            if metrics_from is not None:
                new_phantoms[1] = (new_phantoms[0][0] + metrics_from, 0)
        shift = new_phantoms[0][0]
        contours = [[(x - shift, y, on) for x, y, on in contour] for contour in contours]
        self.cache[glyph] = (contours, new_phantoms[1][0] - shift)
        return self.cache[glyph]


# ---------------------------------------------------------------- Kerning

class Kerning:
    """The pair adjustments of the "kern" feature in the GPOS table."""

    def __init__(self, instance):
        self.instance = instance
        self.font = font = instance.font
        self.lookups = []
        self.store = self.read_store()
        if "GPOS" not in font.tables:
            return
        gpos = font.tables["GPOS"][0]
        features = gpos + font.u16(gpos + 6)
        lookups = gpos + font.u16(gpos + 8)
        wanted = set()
        for i in range(font.u16(features)):
            tag = font.data[features + 2 + 6 * i:features + 6 + 6 * i]
            if tag == b"kern":
                feature = features + font.u16(features + 6 + 6 * i)
                wanted.update(font.u16(feature + 4 + 2 * k) for k in range(font.u16(feature + 2)))
        for index in sorted(wanted):
            lookup = lookups + font.u16(lookups + 2 + 2 * index)
            kind = font.u16(lookup)
            subtables = []
            for k in range(font.u16(lookup + 4)):
                subtable = lookup + font.u16(lookup + 6 + 2 * k)
                real = kind
                if kind == 9:
                    real = font.u16(subtable + 2)
                    subtable += font.u32(subtable + 4)
                if real == 2:
                    subtables.append(subtable)
            if subtables:
                self.lookups.append(subtables)

    def read_store(self):
        """The variation store of GDEF, which makes kerning follow the weight."""
        font = self.font
        if "GDEF" not in font.tables:
            return None
        gdef = font.tables["GDEF"][0]
        if font.u16(gdef + 2) < 3 or not font.u32(gdef + 14):
            return None
        store = gdef + font.u32(gdef + 14)
        regions_at = store + font.u32(store + 2)
        axis_count, region_count = font.u16(regions_at), font.u16(regions_at + 2)
        scalars = []
        for r in range(region_count):
            at = regions_at + 4 + r * axis_count * 6
            start = [font.i16(at + 6 * a) / 16384 for a in range(axis_count)]
            peak = [font.i16(at + 6 * a + 2) / 16384 for a in range(axis_count)]
            end = [font.i16(at + 6 * a + 4) / 16384 for a in range(axis_count)]
            scalars.append(tuple_scalar(self.instance.coordinates, peak, start, end))
        datas = [store + font.u32(store + 8 + 4 * i) for i in range(font.u16(store + 6))]
        return scalars, datas

    def variation(self, outer, inner):
        font = self.font
        scalars, datas = self.store
        at = datas[outer]
        word_count, region_count = font.u16(at + 2), font.u16(at + 4)
        long_words = bool(word_count & 0x8000)
        word_count &= 0x7FFF
        big, small = (4, 2) if long_words else (2, 1)
        regions = [font.u16(at + 6 + 2 * i) for i in range(region_count)]
        row = at + 6 + 2 * region_count + inner * (word_count * big + (region_count - word_count) * small)
        total = 0.0
        for i, region in enumerate(regions):
            size = big if i < word_count else small
            value = int.from_bytes(font.data[row:row + size], "big", signed=True)
            row += size
            total += value * scalars[region]
        return total

    def coverage(self, at, glyph):
        font = self.font
        if font.u16(at) == 1:
            for i in range(font.u16(at + 2)):
                if font.u16(at + 4 + 2 * i) == glyph:
                    return i
            return None
        for i in range(font.u16(at + 2)):
            start, end, index = struct.unpack_from(">HHH", font.data, at + 4 + 6 * i)
            if start <= glyph <= end:
                return index + glyph - start
        return None

    def class_of(self, at, glyph):
        font = self.font
        if font.u16(at) == 1:
            start, count = font.u16(at + 2), font.u16(at + 4)
            return font.u16(at + 6 + 2 * (glyph - start)) if start <= glyph < start + count else 0
        for i in range(font.u16(at + 2)):
            start, end, kind = struct.unpack_from(">HHH", font.data, at + 4 + 6 * i)
            if start <= glyph <= end:
                return kind
        return 0

    def x_advance(self, at, form, base):
        """Reads the advance change out of a value record."""
        font = self.font
        value = 0.0
        if form & 4:
            value = font.i16(at + 2 * bin(form & 3).count("1"))
        if form & 0x40 and self.store:
            offset = font.u16(at + 2 * bin(form & 0x3F).count("1"))
            if offset and font.u16(base + offset + 4) == 0x8000:
                value += self.variation(font.u16(base + offset), font.u16(base + offset + 2))
        return value

    def pair(self, first, second):
        font = self.font
        total = 0.0
        for subtables in self.lookups:
            for table in subtables:
                index = self.coverage(table + font.u16(table + 2), first)
                if index is None:
                    continue
                form1, form2 = font.u16(table + 4), font.u16(table + 6)
                size1, size2 = 2 * bin(form1).count("1"), 2 * bin(form2).count("1")
                if font.u16(table) == 1:
                    pairs = table + font.u16(table + 10 + 2 * index)
                    step = 2 + size1 + size2
                    low, high = 0, font.u16(pairs)
                    while low < high:
                        middle = (low + high) // 2
                        if font.u16(pairs + 2 + step * middle) < second:
                            low = middle + 1
                        else:
                            high = middle
                    record = pairs + 2 + step * low
                    if low < font.u16(pairs) and font.u16(record) == second:
                        total += self.x_advance(record + 2, form1, pairs)
                        break
                    continue
                class1 = self.class_of(table + font.u16(table + 8), first)
                class2 = self.class_of(table + font.u16(table + 10), second)
                count2 = font.u16(table + 14)
                record = table + 16 + (class1 * count2 + class2) * (size1 + size2)
                total += self.x_advance(record, form1, table)
                break
        return total


# ---------------------------------------------------------------- Output

def middle(a, b):
    return ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2)


def tidy(contour):
    """Whole numbers, starting on the outline, without points that follow from others."""
    points = [(round(x), round(y), on) for x, y, on in contour]
    kept = []
    for p in points:
        if not (kept and kept[-1] == p and p[2]):
            kept.append(p)
    points = kept
    if len(points) < 2:
        return []
    for i, p in enumerate(points):
        if p[2]:
            points = points[i:] + points[:i]
            break
    else:
        x, y = middle(points[-1], points[0])
        points = [(round(x), round(y), True)] + points
    kept = [points[0]]
    for i in range(1, len(points)):
        before, here, after = points[i - 1], points[i], points[(i + 1) % len(points)]
        implied = (here[2] and not before[2] and not after[2]
                   and before[0] + after[0] == 2 * here[0] and before[1] + after[1] == 2 * here[1])
        if not implied:
            kept.append(here)
    return kept


def encode(contours):
    out = bytearray()
    last_x = last_y = 0
    for contour in contours:
        for i, (x, y, on) in enumerate(contour):
            flag = int(on) | (2 if i == len(contour) - 1 else 0)
            tail = b""
            for shift, delta in ((2, x - last_x), (4, y - last_y)):
                if delta == 0:
                    continue
                if -128 <= delta <= 127:
                    flag |= 1 << shift
                    tail += struct.pack("<b", delta)
                else:
                    flag |= 2 << shift
                    tail += struct.pack("<h", delta)
            out.append(flag)
            out += tail
            last_x, last_y = x, y
    return bytes(out)


def bounds(contours):
    xs = [p[0] for c in contours for p in c]
    ys = [p[1] for c in contours for p in c]
    if not xs:
        return (0, 0, 0, 0)
    return (min(xs), min(ys), max(xs), max(ys))


def scaled_glyph(instance, glyph):
    scale = 1000 / instance.font.units
    contours, advance = instance.glyph(glyph)
    contours = [tidy([(x * scale, y * scale, on) for x, y, on in c]) for c in contours]
    return [c for c in contours if c], round(advance * scale)


def unknown_box(cap, advance):
    left, right, stroke = advance // 8, advance - advance // 8, 60
    outer = [(left, 0, True), (left, cap, True), (right, cap, True), (right, 0, True)]
    inner = [(left + stroke, stroke, True), (right - stroke, stroke, True),
             (right - stroke, cap - stroke, True), (left + stroke, cap - stroke, True)]
    return [outer, inner]


def build_font(path, values, with_kerning):
    font = Font(path)
    instance = Instance(font, values)
    scale = 1000 / font.units
    codes = [c for c in CHARACTERS if c in font.cmap]
    assert codes[:95] == list(range(0x20, 0x7F)), "a font has to have all of ASCII"
    cap = round(font.cap_height * scale)
    glyphs = [scaled_glyph(instance, font.cmap[c]) for c in codes]
    glyphs.append((unknown_box(cap, 600), 600))

    pairs = []
    starts = []
    if with_kerning:
        kerning = Kerning(instance)
        for first in range(0x20, 0x80):
            starts.append(len(pairs))
            if first == 0x7F:
                continue
            for second in range(0x21, 0x7F):
                value = kerning.pair(font.cmap[first], font.cmap[second]) * scale
                if abs(value) >= SMALLEST_KERNING:
                    pairs.append((second, max(-128, min(127, round(value / 2)))))

    records, outlines = bytearray(), bytearray()
    for contours, advance in glyphs:
        records += struct.pack("<HHhhhh", len(outlines), advance, *bounds(contours))
        outlines += encode(contours)
    records += struct.pack("<HHhhhh", len(outlines), 0, 0, 0, 0, 0)
    assert len(outlines) < 0x10000, "the offsets are too small for these outlines"

    out = bytearray(b"UFNT")
    out += struct.pack("<6H", 1000, round(font.ascent * scale), round(font.descent * scale),
                       cap, len(codes), len(pairs))
    out += struct.pack("<%dH" % len(codes), *codes)
    out += records
    if pairs:
        out += struct.pack("<96H", *starts)
        for second, value in pairs:
            out += struct.pack("<Bb", second, value)
    out += outlines
    return bytes(out), len(codes), len(pairs)


# ---------------------------------------------------------------- Vector drawings

def cubic_to_quadratics(p0, p1, p2, p3, pieces=4):
    def split(points, t):
        left, right = [points[0]], [points[-1]]
        while len(points) > 1:
            points = [((1 - t) * a[0] + t * b[0], (1 - t) * a[1] + t * b[1])
                      for a, b in zip(points, points[1:])]
            left.append(points[0])
            right.append(points[-1])
        return left, right[::-1]

    rest = [p0, p1, p2, p3]
    for i in range(pieces):
        part, rest = split(rest, 1 / (pieces - i))
        a, b, c, d = part
        control = ((3 * (b[0] + c[0]) - a[0] - d[0]) / 4, (3 * (b[1] + c[1]) - a[1] - d[1]) / 4)
        yield control, d


def arc_points(centre, radius_x, radius_y, turn, start, sweep):
    """Quadratic pieces (control, end) of a part of an ellipse; angles in radians."""
    count = max(1, math.ceil(abs(sweep) / (math.pi / 4) - 1e-9))
    step = sweep / count
    cos_turn, sin_turn = math.cos(turn), math.sin(turn)

    def at(angle, far=1.0):
        x, y = radius_x * math.cos(angle) * far, radius_y * math.sin(angle) * far
        return (centre[0] + x * cos_turn - y * sin_turn, centre[1] + x * sin_turn + y * cos_turn)

    for i in range(count):
        a = start + i * step
        yield at(a + step / 2, 1 / math.cos(step / 2)), at(a + step)


def svg_arc(p0, radius_x, radius_y, turn, large, sweep_flag, p1):
    turn = math.radians(turn)
    radius_x, radius_y = abs(radius_x), abs(radius_y)
    if not radius_x or not radius_y or p0 == p1:
        yield middle(p0, p1), p1
        return
    cos_turn, sin_turn = math.cos(turn), math.sin(turn)
    half_x, half_y = (p0[0] - p1[0]) / 2, (p0[1] - p1[1]) / 2
    x = cos_turn * half_x + sin_turn * half_y
    y = -sin_turn * half_x + cos_turn * half_y
    grow = (x / radius_x) ** 2 + (y / radius_y) ** 2
    if grow > 1:
        radius_x, radius_y = radius_x * math.sqrt(grow), radius_y * math.sqrt(grow)
    top = (radius_x * radius_y) ** 2 - (radius_x * y) ** 2 - (radius_y * x) ** 2
    bottom = (radius_x * y) ** 2 + (radius_y * x) ** 2
    factor = math.sqrt(max(0.0, top / bottom))
    if large == sweep_flag:
        factor = -factor
    cx, cy = factor * radius_x * y / radius_y, -factor * radius_y * x / radius_x
    centre = (cos_turn * cx - sin_turn * cy + (p0[0] + p1[0]) / 2,
              sin_turn * cx + cos_turn * cy + (p0[1] + p1[1]) / 2)
    start = math.atan2((y - cy) / radius_y, (x - cx) / radius_x)
    end = math.atan2((-y - cy) / radius_y, (-x - cx) / radius_x)
    sweep = (end - start) % (2 * math.pi)
    if not sweep_flag:
        sweep -= 2 * math.pi
    yield from arc_points(centre, radius_x, radius_y, turn, start, sweep)


def parse_path(text, move=(0, 0)):
    tokens = re.findall(r"[A-Za-z]|[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?", text)
    contours, contour = [], []
    pen = start = (0.0, 0.0)
    command, last_control, last_kind = None, None, None
    at = 0

    def number():
        nonlocal at
        value = float(tokens[at])
        at += 1
        return value

    def point(relative):
        x, y = number(), number()
        return (x + pen[0], y + pen[1]) if relative else (x, y)

    def close():
        nonlocal contour
        if len(contour) > 1:
            if contour[-1][2] and contour[-1][:2] == contour[0][:2]:
                contour.pop()
            contours.append(contour)
        contour = []

    def add(p, on=True):
        if not contour:
            contour.append((pen[0], pen[1], True))
        contour.append((p[0], p[1], on))

    while at < len(tokens):
        if tokens[at].isalpha():
            command = tokens[at]
            at += 1
        letter, relative = command.upper(), command.islower()
        kind = None
        if letter == "Z":
            close()
            pen = start
            command = None
        elif letter == "M":
            close()
            pen = start = point(relative)
            command = "l" if relative else "L"
        elif letter in "LHV":
            if letter == "L":
                end = point(relative)
            elif letter == "H":
                end = (number() + (pen[0] if relative else 0), pen[1])
            else:
                end = (pen[0], number() + (pen[1] if relative else 0))
            add(end)
            pen = end
        elif letter in "QT":
            if letter == "Q":
                control = point(relative)
            elif last_kind == "Q":
                control = (2 * pen[0] - last_control[0], 2 * pen[1] - last_control[1])
            else:
                control = pen
            end = point(relative)
            add(control, False)
            add(end)
            pen, last_control, kind = end, control, "Q"
        elif letter in "CS":
            if letter == "C":
                first = point(relative)
            elif last_kind == "C":
                first = (2 * pen[0] - last_control[0], 2 * pen[1] - last_control[1])
            else:
                first = pen
            second = point(relative)
            end = point(relative)
            for control, p in cubic_to_quadratics(pen, first, second, end):
                add(control, False)
                add(p)
            pen, last_control, kind = end, second, "C"
        elif letter == "A":
            radius_x, radius_y, turn = number(), number(), number()
            large, sweep = number() != 0, number() != 0
            end = point(relative)
            for control, p in svg_arc(pen, radius_x, radius_y, turn, large, sweep, end):
                add(control, False)
                add(p)
            pen = end
        else:
            raise ValueError("unknown path command " + letter)
        last_kind = kind
    close()
    return [[(x + move[0], y + move[1], on) for x, y, on in c] for c in contours]


def read_drawable(path):
    text = path.read_text(encoding="utf-8")
    size = 960 / float(re.search(r'viewportWidth="([\d.]+)"', text)[1])
    move_x = re.search(r'translateX="(-?[\d.]+)"', text)
    move_y = re.search(r'translateY="(-?[\d.]+)"', text)
    move = (float(move_x[1]) if move_x else 0, float(move_y[1]) if move_y else 0)
    contours = []
    for data in re.findall(r'pathData="([^"]*)"', text):
        contours += parse_path(data, move)
    return [[(x * size, y * size, on) for x, y, on in c] for c in contours]


# ---------------------------------------------------------------- Own icons
# All shapes go clockwise on the screen. A hole goes the other way round.

def reverse(contour):
    return [contour[0]] + contour[1:][::-1]


def on_circle(centre, radius, angle):
    return (centre[0] + radius * math.cos(angle), centre[1] + radius * math.sin(angle))


def arc_into(contour, centre, radius, start, sweep):
    for control, end in arc_points(centre, radius, radius, 0, start, sweep):
        contour.append((*control, False))
        contour.append((*end, True))


def circle(x, y, radius):
    contour = [(x + radius, y, True)]
    arc_into(contour, (x, y), radius, 0, 2 * math.pi)
    contour.pop()
    return contour


def rounded(points, radius):
    """A polygon with its corners turned into curves."""
    out = []
    for i, p in enumerate(points):
        neighbours = []
        for other in (points[i - 1], points[(i + 1) % len(points)]):
            length = math.dist(p, other)
            part = min(radius, length / 2) / length
            neighbours.append((p[0] + (other[0] - p[0]) * part, p[1] + (other[1] - p[1]) * part))
        out += [(*neighbours[0], True), (*p, False), (*neighbours[1], True)]
    return out


def box(x0, y0, x1, y1, radius):
    radius = min(radius, (x1 - x0) / 2, (y1 - y0) / 2)
    contour = [(x0 + radius, y0, True)]
    for centre, start in (((x1 - radius, y0 + radius), -90), ((x1 - radius, y1 - radius), 0),
                          ((x0 + radius, y1 - radius), 90), ((x0 + radius, y0 + radius), 180)):
        angle = math.radians(start)
        contour.append((*on_circle(centre, radius, angle), True))
        arc_into(contour, centre, radius, angle, math.pi / 2)
    return contour


def frame(x0, y0, x1, y1, radius, stroke=80):
    return [box(x0, y0, x1, y1, radius),
            reverse(box(x0 + stroke, y0 + stroke, x1 - stroke, y1 - stroke, max(radius - stroke, 8)))]


def side(points, half, closed, contour):
    """One side of a line, to its left going along, with round joins."""
    count = len(points)
    segments = []
    for i in range(count if closed else count - 1):
        a, b = points[i], points[(i + 1) % count]
        length = math.dist(a, b)
        normal = ((b[1] - a[1]) / length, -(b[0] - a[0]) / length)
        segments.append((a, b, normal))

    def shifted(p, n):
        return (p[0] + n[0] * half, p[1] + n[1] * half)

    def join(before, after):
        corner = before[1]
        n1, n2 = before[2], after[2]
        cross = n1[0] * n2[1] - n1[1] * n2[0]
        if abs(cross) < 1e-9:
            contour.append((*shifted(corner, n2), True))
        elif cross > 0:
            start = math.atan2(n1[1], n1[0])
            sweep = (math.atan2(n2[1], n2[0]) - start) % (2 * math.pi)
            contour.append((*shifted(corner, n1), True))
            arc_into(contour, corner, half, start, sweep)
        else:
            scale = half / (1 + n1[0] * n2[0] + n1[1] * n2[1])
            contour.append((corner[0] + (n1[0] + n2[0]) * scale,
                            corner[1] + (n1[1] + n2[1]) * scale, True))

    if closed:
        for i, segment in enumerate(segments):
            join(segments[i - 1], segment)
    else:
        contour.append((*shifted(segments[0][0], segments[0][2]), True))
        for before, after in zip(segments, segments[1:]):
            join(before, after)
        contour.append((*shifted(segments[-1][1], segments[-1][2]), True))


def line(*points, width=80):
    """An open line with round ends, as one contour."""
    half = width / 2
    points = list(points)
    contour = []
    for way in (points, points[::-1]):
        side(way, half, False, contour)
        a, b = way[-2], way[-1]
        angle = math.atan2(b[1] - a[1], b[0] - a[0])
        arc_into(contour, b, half, angle - math.pi / 2, math.pi)
    contour.pop()
    return contour


def area_sign(points):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))


def ring(points, width=80):
    """The outline of a polygon that was given clockwise: outside and hole."""
    assert area_sign(points) > 0
    outer, inner = [], []
    side(points, width / 2, True, outer)
    side(points[::-1], width / 2, True, inner)
    return [outer, inner]


def solid(points, width=80):
    """The same polygon, filled to the outer edge of its outline."""
    return [ring(points, width)[0]]


def arc(x, y, radius, start, end, width=80):
    """A thick part of a circle with round ends; angles in degrees, clockwise."""
    half = width / 2
    a, b = math.radians(start), math.radians(end)
    contour = [(*on_circle((x, y), radius + half, a), True)]
    arc_into(contour, (x, y), radius + half, a, b - a)
    arc_into(contour, on_circle((x, y), radius, b), half, b, math.pi)
    arc_into(contour, (x, y), radius - half, b, a - b)
    arc_into(contour, on_circle((x, y), radius, a), half, a + math.pi, math.pi)
    contour.pop()
    return contour


def kept(points, gap):
    """The runs of a line that are away from the line that crosses something out."""
    runs, run = [], []
    for a, b in zip(points, points[1:]):
        steps = max(1, int(math.dist(a, b) / 4))
        for k in range(steps + 1):
            p = (a[0] + (b[0] - a[0]) * k / steps, a[1] + (b[1] - a[1]) * k / steps)
            if abs(p[0] - p[1]) / math.sqrt(2) > gap:
                if not run or math.dist(run[-1], p) > 8:
                    run.append(p)
            else:
                runs.append(run)
                run = []
    runs.append(run)
    return [r for r in runs if len(r) > 1 and math.dist(r[0], r[-1]) > 30]


def wifi(arcs, crossed=False):
    """As on Android: a dot and two thick arcs. Arcs that the signal does not
    reach stay as thin lines, as an icon has only one color."""
    x, y = 480, 724
    shapes = [circle(x, 708, 92)]
    for number, radius in enumerate((276, 504)):
        width = 116 if number < arcs else 40
        if not crossed:
            shapes.append(arc(x, y, radius, 224, 316, width=width))
            continue
        points = [on_circle((x, y), radius, math.radians(a)) for a in range(224, 317, 2)]
        shapes += [line(*run, width=width) for run in kept(points, 135)]
    if crossed:
        shapes.append(line((140, 140), (820, 820), width=96))
    return shapes


def bell(filled=False, crossed=False):
    """A rounded dome, a straight line under it, and a short clapper."""

    def curve(t):
        points = ((260, 420), (260, 128), (700, 128), (700, 420))
        weights = ((1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t * t * (1 - t), t ** 3)
        return tuple(sum(w * p[i] for w, p in zip(weights, points)) for i in (0, 1))

    dome = [(260, 660)] + [curve(k / 16) for k in range(17)] + [(700, 660)]
    base, clapper = [(180, 672), (780, 672)], [(420, 820), (540, 820)]
    if crossed:
        shapes = [line(*run, width=92) for part in (dome, base, clapper) for run in kept(part, 112)]
        return shapes + [line((140, 140), (820, 820), width=92)]
    body = solid(dome, width=92) if filled else [line(*dome, width=92)]
    return body + [line(*base, width=92), line(*clapper, width=92)]


SPEAKER = [(160, 360), (300, 360), (460, 200), (460, 760), (300, 600), (160, 600)]
FOLDER = [(120, 200), (390, 200), (470, 280), (840, 280), (840, 760), (120, 760)]
PAGE = [(200, 120), (560, 120), (760, 320), (760, 840), (200, 840)]
DISK = [(160, 160), (650, 160), (800, 310), (800, 800), (160, 800)]
BOLT = [(500, 310), (320, 510), (420, 510), (380, 650), (580, 440), (470, 440)]
PLANE = [(860, 640), (860, 560), (540, 360), (540, 140), (480, 80), (420, 140), (420, 360),
         (100, 560), (100, 640), (420, 540), (420, 760), (340, 820), (340, 880), (480, 840),
         (620, 880), (620, 820), (540, 760), (540, 540)]


def globe():
    """A circle with the equator, and one meridian on each side."""

    def oval(side):
        turn = [math.radians(-90 + side * 180 * k / 16) for k in range(17)]
        return [(480 + side * abs(math.cos(t)) * 165, 480 + 330 * side * math.sin(t)) for t in turn]

    lines = [line(*oval(side), width=76) for side in (-1, 1)]
    return lines + [line((130, 480), (830, 480), width=76)]


TAG = [(330, 200), (860, 200), (860, 760), (330, 760), (100, 480)]
CALCULATOR_KEYS = [circle(x, y, 56) for y in (510, 690) for x in (330, 480, 630)]
PAW = [circle(480, 650, 190), circle(190, 460, 95), circle(370, 280, 105), circle(590, 280, 105),
       circle(770, 460, 95)]


def own_icons():
    pill_nib = box(870, 390, 940, 570, 34)
    pill = box(40, 260, 830, 700, 150)
    speaker = solid(SPEAKER, width=90)
    cross = [line((600, 380), (800, 580), width=96), line((800, 380), (600, 580), width=96)]
    soft = [arc(470, 480, 170, -50, 50, width=96)]
    loud = soft + [arc(470, 480, 330, -50, 50, width=96)]
    chip_pins = []
    for at in (360, 480, 600):
        chip_pins += [line((at, 110), (at, 240), width=88), line((at, 720), (at, 850), width=88),
                      line((110, at), (240, at), width=88), line((720, at), (850, at), width=88)]
    wires = [line((480, 340), (480, 480), width=92),
             line((210, 620), (210, 480), (750, 480), (750, 620), width=92)]
    boxes = [box(*b, 56) for b in ((340, 100, 620, 370), (90, 590, 340, 860), (620, 590, 870, 860))]
    headset = [arc(480, 500, 340, 180, 360, width=96), box(100, 480, 320, 800, 88),
               box(640, 480, 860, 800, 88)]
    plane = PLANE if area_sign(PLANE) > 0 else PLANE[::-1]
    rune = [(280, 300), (672, 664), (480, 840), (480, 120), (672, 296), (280, 660)]
    prompt = [(260, 360), (380, 480), (260, 600)]
    return {
        "terminal": frame(70, 150, 890, 810, 140, 96)
        + [line(*prompt, width=96), line((490, 600), (690, 600), width=96)],
        "terminal_fill": [box(70, 150, 890, 810, 140), reverse(line(*prompt, width=96)),
                          reverse(line((490, 600), (690, 600), width=96))],
        "folder": ring(FOLDER),
        "folder_fill": solid(FOLDER),
        "file": ring(PAGE) + [line((550, 130), (550, 330), (750, 330), width=70)],
        "file_fill": solid(PAGE) + [reverse(line((540, 190), (540, 340), (690, 340), width=60))],
        "save": ring(DISK) + [line((300, 290), (580, 290)), circle(480, 610, 100)],
        "save_fill": solid(DISK) + [reverse(box(260, 250, 620, 370, 30)), reverse(circle(480, 610, 110))],
        "copy": frame(280, 240, 840, 880, 100) + [line((160, 680), (160, 120), (640, 120))],
        "copy_fill": [box(280, 240, 840, 880, 100), line((160, 680), (160, 120), (640, 120))],
        "power": [arc(480, 500, 330, -50, 230, width=112), line((480, 120), (480, 450), width=112)],
        "wifi": wifi(2),
        "wifi_2": wifi(1),
        "wifi_1": wifi(0),
        "wifi_off": wifi(2, crossed=True),
        "ethernet": boxes + wires,
        "ethernet_fill": boxes + wires,
        "battery": frame(40, 260, 830, 700, 150, 96) + [pill_nib],
        "battery_fill": [pill, pill_nib],
        "battery_charging": [pill, reverse(rounded(BOLT, 12)), pill_nib],
        "volume_off": speaker + cross,
        "volume_off_fill": speaker + cross,
        "volume_down": speaker + soft,
        "volume_down_fill": speaker + soft,
        "volume_up": speaker + loud,
        "volume_up_fill": speaker + loud,
        "bell": bell(),
        "bell_fill": bell(filled=True),
        "bell_off": bell(crossed=True),
        "do_not_disturb": [circle(480, 480, 392), reverse(circle(480, 480, 296)),
                           line((330, 480), (630, 480), width=96)],
        "airplane": solid(plane, width=32),
        "bluetooth": [line(*rune, width=92)],
        "headset": headset,
        "minimize": [line((240, 480), (720, 480))],
        "maximize": frame(200, 200, 760, 760, 150),
        "restore": frame(190, 310, 650, 770, 120) + [line((340, 190), (700, 190), (738, 204), (756, 222), (770, 260), (770, 620))],
        "memory": [box(220, 220, 740, 740, 100), reverse(box(360, 360, 600, 600, 44))] + chip_pins,
        "memory_fill": [box(220, 220, 740, 740, 100), reverse(box(390, 390, 570, 570, 30))] + chip_pins,
        "speed": [arc(480, 540, 340, 150, 390, width=108), line((480, 540), (650, 370), width=100),
                  circle(480, 540, 96)],
        "log_out": [line((400, 160), (170, 160), (170, 800), (400, 800), width=104),
                    line((390, 480), (810, 480), width=104),
                    line((650, 320), (810, 480), (650, 640), width=104)],
        "arrow_up": [line((480, 760), (480, 200)), line((240, 440), (480, 200), (720, 440))],
        "arrow_down": [line((480, 200), (480, 760)), line((240, 520), (480, 760), (720, 520))],
        "music_note": [circle(360, 690, 150), reverse(circle(360, 690, 70)),
                       line((470, 690), (470, 170)), line((470, 180), (690, 250), width=130)],
        "music_note_fill": [circle(360, 690, 150), line((470, 690), (470, 170)),
                            line((470, 180), (690, 250), width=130)],
        "menu": [line((160, y), (800, y)) for y in (240, 480, 720)],
        "usb": frame(230, 340, 730, 890, 130) + frame(310, 70, 650, 420, 60)
        + [line((430, 200), (430, 240), width=60), line((530, 200), (530, 240), width=60)],
        "usb_fill": [box(230, 370, 730, 890, 130)] + frame(310, 70, 650, 420, 60)
        + [line((430, 200), (430, 240), width=60), line((530, 200), (530, 240), width=60)],
        "globe": [circle(480, 480, 392), reverse(circle(480, 480, 304))] + globe(),
        "globe_fill": [circle(480, 480, 400)] + [reverse(part) for part in globe()],
        "person": [circle(480, 300, 190), reverse(circle(480, 300, 106))]
        + frame(140, 550, 820, 860, 150, 84),
        "person_fill": [circle(480, 300, 190), box(140, 550, 820, 860, 150)],
        "backspace": ring(TAG)
        + [line((480, 380), (680, 580)), line((680, 380), (480, 580))],
        "calculate": frame(140, 100, 820, 860, 140) + [box(290, 240, 670, 370, 40)] + CALCULATOR_KEYS,
        "calculate_fill": [box(140, 100, 820, 860, 140), reverse(box(280, 230, 680, 380, 50))]
        + [reverse(key) for key in CALCULATOR_KEYS],
        "paw": PAW,
        "code": [line((330, 270), (120, 480), (330, 690), width=100), line((630, 270), (840, 480), (630, 690), width=100),
                 line((540, 190), (420, 770), width=88)],
    }


GOOGLE_ICONS = """search close settings home image edit delete add check chevron_left
chevron_right arrow_back arrow_forward more_horiz apps dark_mode light_mode palette wallpaper
volume_up info schedule calendar_month restart_alt keyboard notes content_paste lock visibility
share download upload open_in_new undo history cloud extension bar_chart tune auto_awesome
celebration push_pin stop skip_next emoji_objects""".split()


def build_icons(folder):
    icons = {}
    for name in GOOGLE_ICONS:
        for full in (name, name + "_fill"):
            path = folder / ("ms_%s.xml" % full)
            if path.exists():
                icons[full] = read_drawable(path)
            elif full == name:
                sys.exit("there is no " + str(path))
    icons.update(own_icons())

    offsets, outlines = [], bytearray()
    for contours in icons.values():
        offsets.append(len(outlines))
        contours = [tidy(c) for c in contours]
        outlines += encode([c for c in contours if c])
    offsets.append(len(outlines))
    assert len(outlines) < 0x10000
    data = b"UICN" + struct.pack("<H", len(icons)) + struct.pack("<%dH" % len(offsets), *offsets) + outlines

    names = ["// Made by tools/make-fonts.py.", "", "impl Icon {"]
    for number, name in enumerate(icons):
        names.append("    pub const %s: Icon = Icon(%d);" % (name.upper(), number))
    names += ["}", ""]
    return data, "\n".join(names), list(icons)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--sans", type=Path, help="the variable Google Sans Flex")
    parser.add_argument("--mono", type=Path, help="JetBrains Mono Regular")
    parser.add_argument("--mono-bold", type=Path, help="JetBrains Mono Bold")
    parser.add_argument("--drawables", type=Path, help="folder with the ms_*.xml icons")
    parser.add_argument("--out", type=Path, default=ROOT / "assets")
    args = parser.parse_args()

    fonts = []
    if args.sans:
        for name, weight, optical in (("regular", 400, 18), ("medium", 500, 18), ("bold", 700, 32)):
            values = {"wght": weight, "opsz": optical, "ROND": 100}
            fonts.append(("sans-" + name, args.sans, values, True))
    if args.mono:
        fonts.append(("mono-regular", args.mono, {}, False))
    if args.mono_bold:
        fonts.append(("mono-bold", args.mono_bold, {}, False))
    (args.out / "fonts").mkdir(parents=True, exist_ok=True)
    for name, path, values, kerning in fonts:
        data, glyphs, pairs = build_font(path, values, kerning)
        (args.out / "fonts" / (name + ".bin")).write_bytes(data)
        print("%-13s %6d bytes, %d characters, %d kerning pairs" % (name, len(data), glyphs, pairs))

    if args.drawables:
        data, names, list_of = build_icons(args.drawables)
        (args.out / "icons").mkdir(parents=True, exist_ok=True)
        (args.out / "icons" / "icons.bin").write_bytes(data)
        (args.out / "icons" / "icons.rs").write_text(names, encoding="utf-8", newline="\n")
        print("icons         %6d bytes, %d icons" % (len(data), len(list_of)))


if __name__ == "__main__":
    main()

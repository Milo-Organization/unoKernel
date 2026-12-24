"""Makes programs/assets/roots.bin, the list of those who may vouch for servers.

Usage: python tools/make-roots.py cacert.pem

The file is Mozilla's list in the form that curl and certifi have, for example
from https://curl.se/docs/caextract.html. Programs only need the name and the key
of each root, so everything else stays out.
"""

import base64
import pathlib
import re
import sys


def split(data):
    """Returns the kind, content and whole of the first element, and the rest."""
    length, start = data[1], 2
    if length >= 0x80:
        start += length - 0x80
        length = int.from_bytes(data[2:start], "big")
    end = start + length
    return data[0], data[start:end], data[:end], data[end:]


def name_and_key(certificate):
    content = split(split(certificate)[1])[1]
    parts = []
    while content:
        kind, _, whole, content = split(content)
        # Very old ones have no version.
        if kind != 0xA0:
            parts.append(whole)
    # The number, the method, the issuer, the time, the name, and the key.
    return parts[4], parts[5]


text = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")
found = re.findall("-----BEGIN CERTIFICATE-----(.*?)-----END", text, re.S)
roots = sorted({name_and_key(base64.b64decode(part)) for part in found})
output = b"".join(len(part).to_bytes(2, "big") + part for root in roots for part in root)
place = pathlib.Path(__file__).parent.parent / "programs" / "assets" / "roots.bin"
place.parent.mkdir(exist_ok=True)
place.write_bytes(output)
print(f"{len(roots)} roots, {len(output)} bytes")

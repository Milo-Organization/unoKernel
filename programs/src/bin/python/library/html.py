"""Texts in web pages."""

import re as _re

_NAMES = {'amp': '&', 'lt': '<', 'gt': '>', 'quot': '"', 'apos': "'", 'nbsp': '\xa0', 'copy': '\xa9',
          'reg': '\xae', 'trade': '\u2122', 'hellip': '\u2026', 'mdash': '\u2014', 'ndash': '\u2013',
          'lsquo': '\u2018', 'rsquo': '\u2019', 'ldquo': '\u201c', 'rdquo': '\u201d', 'bull': '\u2022',
          'euro': '\u20ac', 'pound': '\xa3', 'yen': '\xa5', 'cent': '\xa2', 'deg': '\xb0', 'times': '\xd7',
          'divide': '\xf7', 'laquo': '\xab', 'raquo': '\xbb', 'auml': '\xe4', 'ouml': '\xf6', 'uuml': '\xfc',
          'Auml': '\xc4', 'Ouml': '\xd6', 'Uuml': '\xdc', 'szlig': '\xdf', 'eacute': '\xe9', 'egrave': '\xe8',
          'agrave': '\xe0', 'ccedil': '\xe7', 'ntilde': '\xf1', 'larr': '\u2190', 'rarr': '\u2192'}


def escape(s, quote=True):
    s = s.replace('&', '&amp;').replace('<', '&lt;').replace('>', '&gt;')
    return s.replace('"', '&quot;').replace("'", '&#x27;') if quote else s


def unescape(s):
    def change(found):
        name = found[1]
        if name.startswith('#'):
            code = int(name[2:], 16) if name[1:2] in ('x', 'X') else int(name[1:])
            return chr(code) if 0 < code < 0x110000 and not 0xD800 <= code < 0xE000 else '\ufffd'
        return _NAMES.get(name, found[0])
    return _re.sub(r'&(#[0-9]+|#[xX][0-9a-fA-F]+|[a-zA-Z][a-zA-Z0-9]*);?', change, s)

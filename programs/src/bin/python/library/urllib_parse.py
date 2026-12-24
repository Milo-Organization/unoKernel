"""Takes addresses on the web apart, and puts them together."""

from collections import namedtuple as _namedtuple

_SAFE = frozenset(b'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_.-~')


def quote(string, safe='/', encoding='utf-8', errors='strict'):
    data = string if isinstance(string, bytes) else string.encode(encoding, errors)
    allowed = _SAFE | set(safe if isinstance(safe, bytes) else safe.encode('ascii', 'ignore'))
    return ''.join([chr(one) if one in allowed else f'%{one:02X}' for one in data])


def quote_plus(string, safe='', encoding='utf-8', errors='strict'):
    return quote(string, safe + ' ').replace(' ', '+')


def unquote_to_bytes(string):
    data = string.encode() if isinstance(string, str) else string
    first, *parts = data.split(b'%')
    result = [first]
    for part in parts:
        try:
            result.append(bytes([int(part[:2].decode(), 16)]) + part[2:])
        except ValueError:
            result.append(b'%' + part)
    return b''.join(result)


def unquote(string, encoding='utf-8', errors='replace'):
    return unquote_to_bytes(string).decode(encoding, errors)


def unquote_plus(string, encoding='utf-8', errors='replace'):
    return unquote(string.replace('+', ' '), encoding, errors)


def urlencode(query, doseq=False, safe='', encoding=None, errors=None, quote_via=quote_plus):
    pairs = query.items() if hasattr(query, 'items') else query
    result = []
    for name, value in pairs:
        many = value if doseq and not isinstance(value, (str, bytes)) and hasattr(value, '__iter__') else [value]
        for one in many:
            texts = [part if isinstance(part, bytes) else str(part) for part in (name, one)]
            result.append('='.join([quote_via(part, safe) for part in texts]))
    return '&'.join(result)


def parse_qsl(qs, keep_blank_values=False, strict_parsing=False, encoding='utf-8', errors='replace',
              max_num_fields=None, separator='&'):
    result = []
    for part in qs.split(separator):
        if not part:
            continue
        name, is_with, value = part.partition('=')
        if value or keep_blank_values:
            result.append((unquote_plus(name), unquote_plus(value)))
    return result


def parse_qs(qs, *arguments, **named):
    result = {}
    for name, value in parse_qsl(qs, *arguments, **named):
        result.setdefault(name, []).append(value)
    return result


class _Parts:
    def _place(self):
        return self.netloc.rpartition('@')[2]

    @property
    def hostname(self):
        place = self._place()
        name = place[1:].partition(']')[0] if place.startswith('[') else place.partition(':')[0]
        return name.lower() or None

    @property
    def port(self):
        port = self._place().rpartition(']')[2].partition(':')[2]
        if not port:
            return None
        if not port.isdigit():
            raise ValueError(f'Port could not be cast to integer value as {port!r}')
        if int(port) > 65535:
            raise ValueError('Port out of range 0-65535')
        return int(port)

    @property
    def username(self):
        person, has, _ = self.netloc.rpartition('@')
        return person.partition(':')[0] if has else None

    @property
    def password(self):
        person, _, _ = self.netloc.rpartition('@')
        _, has, password = person.partition(':')
        return password if has else None


class SplitResult(_Parts, _namedtuple('SplitResult', 'scheme netloc path query fragment')):
    def geturl(self):
        return urlunsplit(self)


class ParseResult(_Parts, _namedtuple('ParseResult', 'scheme netloc path params query fragment')):
    def geturl(self):
        return urlunparse(self)


def urlsplit(url, scheme='', allow_fragments=True):
    url = url.strip()
    place = url.find(':')
    if place > 0 and url[0].isalpha() and all(one.isalnum() or one in '+-.' for one in url[:place]):
        scheme, url = url[:place].lower(), url[place + 1:]
    netloc = query = fragment = ''
    if url.startswith('//'):
        end = min([at for at in (url.find(sign, 2) for sign in '/?#') if at >= 0], default=len(url))
        netloc, url = url[2:end], url[end:]
    if allow_fragments:
        url, _, fragment = url.partition('#')
    url, _, query = url.partition('?')
    return SplitResult(scheme, netloc, url, query, fragment)


def urlparse(url, scheme='', allow_fragments=True):
    scheme, netloc, path, query, fragment = urlsplit(url, scheme, allow_fragments)
    params = ''
    if ';' in path[path.rfind('/') + 1:]:
        path, _, params = path.rpartition(';')
    return ParseResult(scheme, netloc, path, params, query, fragment)


def urlunsplit(components):
    scheme, netloc, path, query, fragment = components
    url = path
    if netloc:
        url = f"//{netloc}{'/' if path and not path.startswith('/') else ''}{path}"
    if scheme:
        url = f'{scheme}:{url}'
    return url + (f'?{query}' if query else '') + (f'#{fragment}' if fragment else '')


def urlunparse(components):
    scheme, netloc, path, params, query, fragment = components
    return urlunsplit((scheme, netloc, f'{path};{params}' if params else path, query, fragment))


def urldefrag(url):
    start, _, fragment = url.partition('#')
    return start, fragment


def urljoin(base, url, allow_fragments=True):
    if not base:
        return url
    if not url:
        return base
    old, new = urlparse(base), urlparse(url, urlparse(base).scheme)
    if new.scheme != old.scheme:
        return url
    if new.netloc:
        return urlunparse(new)
    if not new.path and not new.params:
        return urlunparse((old.scheme, old.netloc, old.path, old.params, new.query or old.query, new.fragment))
    if new.path.startswith('/'):
        path = new.path
    else:
        path = old.path[:old.path.rfind('/') + 1] + new.path
        if old.netloc and not path.startswith('/'):
            path = '/' + path
    parts = []
    all = path.split('/')
    for part in all:
        if part == '..':
            if len(parts) > 1:
                parts.pop()
        elif part != '.':
            parts.append(part)
    if all[-1] in ('.', '..'):
        parts.append('')
    return urlunparse((old.scheme, old.netloc, '/'.join(parts), new.params, new.query, new.fragment))

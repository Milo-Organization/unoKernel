"""Gets things from the web."""

import _net
from io import BytesIO as _BytesIO
from urllib.error import HTTPError, URLError
from urllib.parse import quote, unquote, urljoin, urlsplit


class Headers:
    """The lines in front of an answer. Big and small letters are the same."""

    def __init__(self, pairs=()):
        self._pairs = list(pairs)

    def get_all(self, name, failobj=None):
        return [value for own, value in self._pairs if own.lower() == name.lower()] or failobj

    def get(self, name, failobj=None):
        return (self.get_all(name) or [failobj])[0]

    def __getitem__(self, name): return self.get(name)
    def __contains__(self, name): return self.get_all(name) is not None
    def __iter__(self): return iter(self.keys())
    def keys(self): return [name for name, _ in self._pairs]
    def values(self): return [value for _, value in self._pairs]
    def items(self): return list(self._pairs)
    def __str__(self): return ''.join([f'{name}: {value}\n' for name, value in self._pairs]) + '\n'

    def get_content_type(self):
        return self.get('content-type', 'text/plain').partition(';')[0].strip().lower()

    def get_content_charset(self, failobj=None):
        for part in self.get('content-type', '').split(';')[1:]:
            name, _, value = part.strip().partition('=')
            if name.lower() == 'charset':
                return value.strip('"\'').lower()
        return failobj


class Request:
    def __init__(self, url, data=None, headers={}, origin_req_host=None, unverifiable=False, method=None):
        self.full_url, self.data, self.method = url, data, method
        self.headers = {}
        for name, value in headers.items():
            self.add_header(name, value)

    def add_header(self, key, val): self.headers[key.capitalize()] = val
    def has_header(self, name): return name in self.headers
    def get_header(self, name, default=None): return self.headers.get(name, default)
    def get_method(self): return self.method or ('GET' if self.data is None else 'POST')
    def get_full_url(self): return self.full_url


class Response:
    def __init__(self, url, status, reason, headers, data):
        self.url, self.status, self.code, self.reason, self.msg = url, status, status, reason, reason
        self.headers = headers
        self._file = _BytesIO(data)

    def getcode(self): return self.status
    def geturl(self): return self.url
    def info(self): return self.headers
    def getheader(self, name, default=None): return self.headers.get(name, default)
    def getheaders(self): return self.headers.items()
    def read(self, amt=None): return self._file.read(-1 if amt is None else amt)
    def readline(self): return self._file.readline()
    def readlines(self): return self._file.readlines()
    def __iter__(self): return iter(self._file)
    def close(self): pass
    def __enter__(self): return self
    def __exit__(self, *error): pass


def _ask(request, url, timeout):
    parts = urlsplit(url)
    if parts.scheme not in ('http', 'https'):
        raise URLError(f'unknown url type: {parts.scheme}')
    is_secure = parts.scheme == 'https'
    host, port = parts.hostname, parts.port or (443 if is_secure else 80)
    if not host:
        raise URLError('no host given')
    path = quote(parts.path or '/', safe="/%:=&?~#+!$,;'@()*[]")
    if parts.query:
        path += '?' + quote(parts.query, safe="/%:=&?~#+!$,;'@()*[]")
    headers = {'Accept-encoding': 'identity', 'Host': parts.netloc.rpartition('@')[2],
               'User-agent': 'Python-urllib/3.15', 'Connection': 'close'}
    headers.update(request.headers)
    if request.data is not None:
        headers.setdefault('Content-type', 'application/x-www-form-urlencoded')
        headers['Content-length'] = str(len(request.data))
    lines = [f'{request.get_method()} {path} HTTP/1.1'] + [f'{name}: {value}' for name, value in headers.items()]
    if any('\r' in line or '\n' in line for line in lines):
        raise ValueError('a header cannot have more than one line')
    try:
        link = _net.connect(host, port, timeout, host if is_secure else None)
    except OSError as error:
        raise URLError(error) from None
    try:
        _net.send(link, '\r\n'.join(lines).encode() + b'\r\n\r\n' + (request.data or b''))
        return _answer(link, request.get_method(), timeout)
    finally:
        _net.close(link)


def _answer(link, method, timeout):
    waiting = b''

    def more():
        nonlocal waiting
        data = _net.receive(link, 65536, timeout)
        waiting += data
        return bool(data)

    def exactly(count):
        nonlocal waiting
        parts, length = [waiting], len(waiting)
        while length < count:
            data = _net.receive(link, 65536, timeout)
            if not data:
                raise URLError('the connection ended too early')
            parts.append(data)
            length += len(data)
        all = b''.join(parts)
        waiting = all[count:]
        return all[:count]

    def line():
        nonlocal waiting
        while b'\r\n' not in waiting:
            if not more():
                raise URLError('Remote end closed connection without response')
        text, _, waiting = waiting.partition(b'\r\n')
        return text.decode('latin-1')
    while True:
        _, _, rest = line().partition(' ')
        status, _, reason = rest.partition(' ')
        pairs = []
        while text := line():
            name, _, value = text.partition(':')
            pairs.append((name, value.strip()))
        if status != '100':
            break
    headers = Headers(pairs)
    if method == 'HEAD' or status in ('204', '304'):
        data = b''
    elif 'chunked' in headers.get('transfer-encoding', '').lower():
        parts = []
        while size := int(line().partition(';')[0], 16):
            parts.append(exactly(size))
            line()
        data = b''.join(parts)
    elif headers.get('content-length') is not None:
        data = exactly(int(headers.get('content-length')))
    else:
        parts = [waiting]
        while part := _net.receive(link, 65536, timeout):
            parts.append(part)
        data = b''.join(parts)
    if headers.get('content-encoding', '').lower() == 'gzip':
        import gzip
        data = gzip.decompress(data)
    return int(status), reason, headers, data


def urlopen(url, data=None, timeout=None, *, context=None):
    request = url if isinstance(url, Request) else Request(url)
    if data is not None:
        request.data = data
    if isinstance(request.data, str):
        raise TypeError('POST data should be bytes, an iterable of bytes, or a file object. It cannot be of type str.')
    url = request.full_url
    for _ in range(10):
        status, reason, headers, content = _ask(request, url, timeout)
        place = headers.get('location')
        if status in (301, 302, 303, 307, 308) and place:
            old, url = urlsplit(url), urljoin(url, place)
            again = Request(url, request.data, request.headers, method=request.method)
            if status in (301, 302, 303):
                again.data = None
                again.method = None if request.method != 'HEAD' else 'HEAD'
            if old.netloc != urlsplit(url).netloc or old.scheme != urlsplit(url).scheme:
                # Another site must not see who this is.
                for name in ('Authorization', 'Cookie'):
                    again.headers.pop(name, None)
            request = again
            continue
        response = Response(url, status, reason, headers, content)
        if status >= 400:
            raise HTTPError(url, status, reason, headers, response)
        return response
    raise HTTPError(url, status, 'The server leads to other places again and again.', headers, None)


def urlretrieve(url, filename=None, reporthook=None, data=None):
    response = urlopen(url, data)
    filename = filename or urlsplit(url).path.rpartition('/')[2] or 'download'
    with open(filename, 'wb') as file:
        file.write(response.read())
    return filename, response.headers


pathname2url, url2pathname = quote, unquote

"""Connections to other devices."""

import _net

AF_INET, SOCK_STREAM, SOL_SOCKET, SO_REUSEADDR, IPPROTO_TCP, TCP_NODELAY = 2, 1, 1, 2, 6, 1
SHUT_RD, SHUT_WR, SHUT_RDWR = 0, 1, 2
AF_INET6, SOCK_DGRAM = 10, 2
error = OSError
timeout = TimeoutError


class gaierror(OSError):
    pass


_timeout = None


def setdefaulttimeout(timeout):
    global _timeout
    _timeout = timeout


def getdefaulttimeout():
    return _timeout


class socket:
    def __init__(self, family=AF_INET, type=SOCK_STREAM, proto=0, fileno=None):
        if family != AF_INET or type != SOCK_STREAM:
            raise OSError(93, 'Only connections with TCP and IPv4 work here')
        self.family, self.type, self.proto = family, type, proto
        self._link = None
        self._timeout = _timeout
        self._address = self._peer = ('0.0.0.0', 0)

    def __enter__(self):
        return self

    def __exit__(self, *error):
        self.close()

    def _need(self):
        if self._link is None:
            raise OSError(107, 'Transport endpoint is not connected')
        return self._link

    def connect(self, address):
        host, port = address[:2]
        self._link = _net.connect(host, port, self._timeout, None)
        self._peer = gethostbyname(host), port

    def connect_ex(self, address):
        try:
            self.connect(address)
        except OSError as error:
            return error.errno or 1
        return 0

    def bind(self, address):
        self._address = address

    def listen(self, backlog=0):
        self._link = _net.listen(self._address[1])

    def accept(self):
        result = _net.accept(self._need(), self._timeout)
        link, *peer = result if isinstance(result, tuple) else (result,)
        other = socket()
        other._link = link
        if peer:
            other._peer = tuple(peer) if len(peer) == 2 else peer[0]
        return other, other._peer

    def send(self, data, flags=0):
        _net.send(self._need(), bytes(data))
        return len(data)

    def sendall(self, data, flags=0):
        self.send(data)

    def recv(self, bufsize, flags=0):
        return _net.receive(self._need(), bufsize, self._timeout)

    def makefile(self, mode='r', buffering=None, *, encoding=None, errors=None, newline=None):
        return _File(self, 'b' in mode)

    def settimeout(self, value): self._timeout = value
    def gettimeout(self): return self._timeout
    def setblocking(self, flag): self._timeout = None if flag else 0.0
    def setsockopt(self, *arguments): pass
    def getpeername(self): return self._peer
    def getsockname(self): return self._address
    def fileno(self): return -1 if self._link is None else 3
    def shutdown(self, how): pass

    def close(self):
        if self._link is not None:
            _net.close(self._link)
            self._link = None


class _File:
    """A connection as a file."""

    def __init__(self, link, is_bytes):
        self._link, self._is_bytes = link, is_bytes
        self._waiting = b''

    def _give(self, count):
        data, self._waiting = self._waiting[:count], self._waiting[count:]
        return data if self._is_bytes else data.decode()

    def _more(self):
        data = self._link.recv(65536)
        self._waiting += data
        return bool(data)

    def read(self, size=-1):
        parts = [self._waiting]
        length = len(self._waiting)
        while size is None or size < 0 or length < size:
            data = self._link.recv(65536)
            if not data:
                break
            parts.append(data)
            length += len(data)
        self._waiting = b''.join(parts)
        return self._give(length if size is None or size < 0 else size)

    def readline(self, limit=-1):
        while b'\n' not in self._waiting and self._more():
            pass
        place = self._waiting.find(b'\n')
        return self._give(len(self._waiting) if place < 0 else place + 1)

    def __iter__(self):
        while line := self.readline():
            yield line

    def write(self, data):
        self._link.sendall(data if self._is_bytes else data.encode())
        return len(data)

    def flush(self): pass
    def close(self): pass
    def __enter__(self): return self
    def __exit__(self, *error): pass


def create_connection(address, timeout=None, source_address=None):
    link = socket()
    link.settimeout(_timeout if timeout is None else timeout)
    link.connect(address)
    return link


def create_server(address, *, backlog=None, **named):
    link = socket()
    link.bind(address)
    link.listen()
    return link


def gethostbyname(hostname):
    if hostname in ('', '0.0.0.0'):
        return '0.0.0.0'
    try:
        return _net.look_up(hostname)
    except OSError as error:
        raise gaierror(-2, 'Name or service not known') from None


def gethostname():
    import _os
    return _os.device()


def getaddrinfo(host, port, *arguments, **named):
    return [(AF_INET, SOCK_STREAM, IPPROTO_TCP, '', (gethostbyname(host), port))]


def inet_aton(ip_string):
    return bytes([int(one) for one in ip_string.split('.')])


def inet_ntoa(packed_ip):
    return '.'.join([str(one) for one in packed_ip])


def htons(x): return int.from_bytes(x.to_bytes(2, 'big'), 'little')
def htonl(x): return int.from_bytes(x.to_bytes(4, 'big'), 'little')
ntohs, ntohl = htons, htonl

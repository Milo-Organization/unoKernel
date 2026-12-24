"""Threads. All of a Python program runs in one, so a new one runs until its end at once."""


class Thread:
    _count = 0

    def __init__(self, group=None, target=None, name=None, args=(), kwargs=None, *, daemon=None):
        Thread._count += 1
        self.name = name or f'Thread-{Thread._count}'
        self.daemon = bool(daemon)
        self.ident = Thread._count
        self._target, self._args, self._kwargs = target, args, kwargs or {}
        self._is_started = False

    def start(self):
        global _now
        if self._is_started:
            raise RuntimeError('threads can only be started once')
        self._is_started = True
        before, _now = _now, self
        try:
            self.run()
        except SystemExit:
            pass
        except Exception:
            import sys
            import traceback
            sys.stderr.write(f'Exception in thread {self.name}:\n')
            traceback.print_exc()
        finally:
            _now = before

    def run(self):
        if self._target is not None:
            self._target(*self._args, **self._kwargs)

    def join(self, timeout=None):
        if not self._is_started:
            raise RuntimeError('cannot join thread before it is started')

    def is_alive(self):
        return False


_main = Thread(name='MainThread')
_now = _main
Thread._count = 0


def current_thread(): return _now
def main_thread(): return _main
def active_count(): return 1
def get_ident(): return _now.ident


class Lock:
    def __init__(self):
        self._count = 0

    def acquire(self, blocking=True, timeout=-1):
        if self._count and not self._can_repeat:
            if blocking:
                raise RuntimeError('this lock would never be free: there is only one thread')
            return False
        self._count += 1
        return True

    _can_repeat = False

    def release(self):
        if not self._count:
            raise RuntimeError('release unlocked lock')
        self._count -= 1

    def locked(self):
        return self._count > 0

    def __enter__(self):
        return self.acquire()

    def __exit__(self, *error):
        self.release()


class RLock(Lock):
    _can_repeat = True


class Event:
    def __init__(self):
        self._is_set = False

    def is_set(self): return self._is_set
    def set(self): self._is_set = True
    def clear(self): self._is_set = False

    def wait(self, timeout=None):
        if not self._is_set:
            if timeout is None:
                raise RuntimeError('this event would never come: there is only one thread')
            import time
            time.sleep(timeout)
        return self._is_set


class Semaphore:
    def __init__(self, value=1):
        self._value = value

    def acquire(self, blocking=True, timeout=None):
        if not self._value:
            if blocking and timeout is None:
                raise RuntimeError('this semaphore would never be free: there is only one thread')
            return False
        self._value -= 1
        return True

    def release(self, n=1): self._value += n
    def __enter__(self): return self.acquire()
    def __exit__(self, *error): self.release()


BoundedSemaphore = Semaphore


class local:
    pass

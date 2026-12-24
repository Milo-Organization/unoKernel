"""Runs modules as programs."""

import sys as _sys


def _run(name, names):
    source, file, is_package = _sys._find(name)
    if is_package:
        __import__(name)
        return _run(f'{name}.__main__', names)
    names.update(__file__=file, __package__=name.rpartition('.')[0])
    _sys.argv[:1] = [file]
    exec(compile(source, file, 'exec'), names)
    return names


def run_module(mod_name, init_globals=None, run_name=None, alter_sys=False):
    return _run(mod_name, {**(init_globals or {}), '__name__': run_name or mod_name})


def run_path(path_name, init_globals=None, run_name=None):
    with open(path_name) as file:
        source = file.read()
    names = {**(init_globals or {}), '__name__': run_name or '<run_path>', '__file__': path_name}
    exec(compile(source, path_name, 'exec'), names)
    return names

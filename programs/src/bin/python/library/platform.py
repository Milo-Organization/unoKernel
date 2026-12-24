"""What this program runs on."""

import _os
import sys as _sys


def system(): return 'unoKernel'
def node(): return _os.device()
def machine(): return 'x86_64'
def processor(): return 'x86_64'
def release(): return ''
def version(): return ''
def architecture(executable=None, bits='', linkage=''): return ('64bit', '')
def python_version(): return '.'.join([str(one) for one in _sys.version_info[:3]])
def python_version_tuple(): return tuple(python_version().split('.'))
def python_implementation(): return _sys.implementation.name
def platform(aliased=False, terse=False): return 'unoKernel-x86_64'

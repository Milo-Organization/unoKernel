"""Asks for passwords."""

import _os


def getpass(prompt='Password: ', stream=None):
    # The terminal cannot hide letters yet, so this says it.
    print('(what you type can be seen)')
    return input(prompt)


def getuser():
    return _os.user()

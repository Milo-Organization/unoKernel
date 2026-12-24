"""Checks whether code does what it should."""

import sys as _sys
import time as _time


class SkipTest(Exception):
    pass


class _Raises:
    def __init__(self, test, wanted, pattern=None):
        self._test, self._wanted, self._pattern = test, wanted, pattern
        self.exception = None

    def __enter__(self):
        return self

    def __exit__(self, kind, error, trace):
        if error is None:
            names = self._wanted.__name__ if isinstance(self._wanted, type) else str(self._wanted)
            self._test.fail(f'{names} not raised')
        if not isinstance(error, self._wanted):
            return False
        self.exception = error
        if self._pattern is not None:
            import re
            if not re.search(self._pattern, str(error)):
                self._test.fail(f'{str(self._pattern)!r} does not match {str(error)!r}')
        return True


class TestCase:
    failureException = AssertionError
    maxDiff = 640

    def __init__(self, methodName='runTest'):
        self._name = methodName
        self._after = []

    def setUp(self): pass
    def tearDown(self): pass
    @classmethod
    def setUpClass(cls): pass
    @classmethod
    def tearDownClass(cls): pass

    def id(self):
        return f'{type(self).__module__}.{type(self).__qualname__}.{self._name}'

    def __str__(self):
        return f'{self._name} ({self.id()})'

    def shortDescription(self):
        text = getattr(self, self._name).__doc__
        return text.strip().split('\n')[0].strip() if text else None

    def addCleanup(self, function, /, *args, **kwargs):
        self._after.append((function, args, kwargs))

    def skipTest(self, reason):
        raise SkipTest(reason)

    def subTest(self, msg=None, **params):
        from contextlib import nullcontext
        return nullcontext()

    def fail(self, msg=None):
        raise self.failureException(msg)

    def _check(self, is_right, text, msg):
        if not is_right:
            self.fail(text if msg is None else f'{text} : {msg}')

    def assertTrue(self, expr, msg=None): self._check(expr, f'{expr!r} is not true', msg)
    def assertFalse(self, expr, msg=None): self._check(not expr, f'{expr!r} is not false', msg)

    def assertEqual(self, first, second, msg=None):
        if first == second:
            return
        text = f'{first!r} != {second!r}'
        if type(first) is type(second) and isinstance(first, (list, tuple)):
            kind = type(first).__name__.capitalize()
            for place, (one, two) in enumerate(zip(first, second)):
                if one != two:
                    text = f'{kind}s differ: {text}\n\nFirst differing element {place}:\n{one!r}\n{two!r}'
                    break
            else:
                text = f'{kind}s differ: {text}'
        self._check(False, text, msg)

    assertListEqual = assertDictEqual = assertTupleEqual = assertSetEqual = assertMultiLineEqual = assertEqual
    assertSequenceEqual = assertEqual

    def assertNotEqual(self, first, second, msg=None): self._check(first != second, f'{first!r} == {second!r}', msg)
    def assertIs(self, expr1, expr2, msg=None): self._check(expr1 is expr2, f'{expr1!r} is not {expr2!r}', msg)
    def assertIsNot(self, expr1, expr2, msg=None): self._check(expr1 is not expr2, f'unexpectedly identical: {expr1!r}', msg)
    def assertIsNone(self, obj, msg=None): self._check(obj is None, f'{obj!r} is not None', msg)
    def assertIsNotNone(self, obj, msg=None): self._check(obj is not None, 'unexpectedly None', msg)
    def assertIn(self, member, container, msg=None): self._check(member in container, f'{member!r} not found in {container!r}', msg)
    def assertNotIn(self, member, container, msg=None): self._check(member not in container, f'{member!r} unexpectedly found in {container!r}', msg)
    def assertIsInstance(self, obj, cls, msg=None): self._check(isinstance(obj, cls), f'{obj!r} is not an instance of {cls!r}', msg)
    def assertNotIsInstance(self, obj, cls, msg=None): self._check(not isinstance(obj, cls), f'{obj!r} is an instance of {cls!r}', msg)
    def assertGreater(self, a, b, msg=None): self._check(a > b, f'{a!r} not greater than {b!r}', msg)
    def assertGreaterEqual(self, a, b, msg=None): self._check(a >= b, f'{a!r} not greater than or equal to {b!r}', msg)
    def assertLess(self, a, b, msg=None): self._check(a < b, f'{a!r} not less than {b!r}', msg)
    def assertLessEqual(self, a, b, msg=None): self._check(a <= b, f'{a!r} not less than or equal to {b!r}', msg)

    def assertAlmostEqual(self, first, second, places=None, msg=None, delta=None):
        size = abs(first - second)
        if delta is not None:
            self._check(size <= delta, f'{first!r} != {second!r} within {delta!r} delta ({size!r} difference)', msg)
        else:
            places = 7 if places is None else places
            self._check(first == second or round(size, places) == 0,
                        f'{first!r} != {second!r} within {places!r} places ({size!r} difference)', msg)

    def assertNotAlmostEqual(self, first, second, places=None, msg=None, delta=None):
        size = abs(first - second)
        is_close = size <= delta if delta is not None else round(size, 7 if places is None else places) == 0
        self._check(not is_close, f'{first!r} == {second!r} within {places or 7!r} places', msg)

    def assertCountEqual(self, first, second, msg=None):
        first, second = list(first), list(second)
        rest = list(second)
        for one in first:
            if one in rest:
                rest.remove(one)
            else:
                self._check(False, f'Element counts were not equal: {first!r} and {second!r}', msg)
        self._check(not rest, f'Element counts were not equal: {first!r} and {second!r}', msg)

    def assertRaises(self, expected_exception, *args, **kwargs):
        checker = _Raises(self, expected_exception)
        if not args:
            return checker
        function, *args = args
        with checker:
            function(*args, **kwargs)

    def assertRaisesRegex(self, expected_exception, expected_regex, *args, **kwargs):
        checker = _Raises(self, expected_exception, expected_regex)
        if not args:
            return checker
        function, *args = args
        with checker:
            function(*args, **kwargs)

    def assertRegex(self, text, expected_regex, msg=None):
        import re
        self._check(re.search(expected_regex, text), f"Regex didn't match: {expected_regex!r} not found in {text!r}", msg)

    def assertNotRegex(self, text, unexpected_regex, msg=None):
        import re
        self._check(not re.search(unexpected_regex, text), f'Regex matched: {unexpected_regex!r} in {text!r}', msg)

    def run(self, result):
        method = getattr(self, self._name)
        reason = getattr(method, '__skip__', None) or getattr(type(self), '__skip__', None)
        result.testsRun += 1
        if reason is not None:
            result.skipped.append((self, reason))
            return 's'
        try:
            try:
                self.setUp()
                try:
                    method()
                finally:
                    self.tearDown()
            finally:
                while self._after:
                    function, args, kwargs = self._after.pop()
                    function(*args, **kwargs)
        except SkipTest as error:
            result.skipped.append((self, str(error)))
            return 's'
        except KeyboardInterrupt:
            raise
        except BaseException as error:
            import traceback
            if getattr(method, '__fails__', False):
                result.expectedFailures.append((self, ''))
                return 'x'
            is_failure = isinstance(error, self.failureException)
            text = ''.join(traceback.format_exception(error))
            (result.failures if is_failure else result.errors).append((self, text))
            return 'F' if is_failure else 'E'
        return '.'


class TestResult:
    def __init__(self):
        self.testsRun = 0
        self.failures, self.errors, self.skipped, self.expectedFailures = [], [], [], []

    def wasSuccessful(self):
        return not self.failures and not self.errors


def _skip(reason):
    def change(one):
        one.__skip__ = reason
        return one
    return change


skip = _skip
def skipIf(condition, reason): return _skip(reason) if condition else lambda one: one
def skipUnless(condition, reason): return _skip(reason) if not condition else lambda one: one


def expectedFailure(one):
    one.__fails__ = True
    return one


class TestSuite:
    def __init__(self, tests=()):
        self._tests = list(tests)

    def addTest(self, test): self._tests.append(test)
    def addTests(self, tests): self._tests.extend(tests)

    def __iter__(self):
        for one in self._tests:
            if isinstance(one, TestSuite):
                yield from one
            else:
                yield one


class TestLoader:
    testMethodPrefix = 'test'

    def getTestCaseNames(self, testCaseClass):
        return sorted([name for name in dir(testCaseClass)
                       if name.startswith('test') and callable(getattr(testCaseClass, name))])

    def loadTestsFromTestCase(self, testCaseClass):
        return TestSuite([testCaseClass(name) for name in self.getTestCaseNames(testCaseClass)])

    def loadTestsFromModule(self, module):
        classes = [one for name, one in sorted(module.__dict__.items())
                   if isinstance(one, type) and issubclass(one, TestCase) and one is not TestCase]
        return TestSuite([self.loadTestsFromTestCase(one) for one in classes])


defaultTestLoader = TestLoader()


class TextTestRunner:
    def __init__(self, stream=None, descriptions=True, verbosity=1, failfast=False, **named):
        self.stream, self.verbosity, self.failfast = stream or _sys.stderr, verbosity, failfast

    def run(self, test):
        result = TestResult()
        write = self.stream.write
        start = _time.monotonic()
        names = {'.': 'ok', 'F': 'FAIL', 'E': 'ERROR', 's': 'skipped', 'x': 'expected failure'}
        last = None
        for one in test:
            if type(one) is not last:
                if last is not None:
                    last.tearDownClass()
                last = type(one)
                last.setUpClass()
            if self.verbosity > 1:
                write(f'{one} ... ')
            letter = one.run(result)
            if self.verbosity > 1:
                reason = f' {result.skipped[-1][1]!r}' if letter == 's' else ''
                write(names[letter] + reason + '\n')
            elif self.verbosity:
                write(letter)
            if self.failfast and letter in 'FE':
                break
        if last is not None:
            last.tearDownClass()
        taken = _time.monotonic() - start
        write('\n')
        for name, all in (('ERROR', result.errors), ('FAIL', result.failures)):
            for one, text in all:
                write('=' * 70 + f'\n{name}: {one}\n' + '-' * 70 + f'\n{text}\n')
        write('-' * 70 + f"\nRan {result.testsRun} test{'' if result.testsRun == 1 else 's'} in {taken:.3f}s\n\n")
        parts = [f'{name}={len(all)}' for name, all in (
            ('failures', result.failures), ('errors', result.errors), ('skipped', result.skipped),
            ('expected failures', result.expectedFailures)) if all]
        more = f" ({', '.join(parts)})" if parts else ''
        state = 'NO TESTS RAN' if not result.testsRun else 'OK' if result.wasSuccessful() else 'FAILED'
        write(state + more + '\n')
        return result


class main:
    def __init__(self, module='__main__', defaultTest=None, argv=None, testRunner=None, exit=True,
                 verbosity=1, failfast=None, **named):
        module = _sys.modules[module] if isinstance(module, str) else module
        argv = _sys.argv if argv is None else argv
        if '-v' in argv[1:] or '--verbose' in argv[1:]:
            verbosity = 2
        tests = defaultTestLoader.loadTestsFromModule(module)
        self.result = TextTestRunner(verbosity=verbosity, failfast=bool(failfast)).run(tests)
        if exit:
            _sys.exit(0 if self.result.wasSuccessful() else 1)


TestProgram = main

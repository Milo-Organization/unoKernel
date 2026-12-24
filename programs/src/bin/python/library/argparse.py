"""Reads what somebody wrote behind the name of a program."""

import os as _os
import sys as _sys

SUPPRESS = '==SUPPRESS=='
OPTIONAL, ZERO_OR_MORE, ONE_OR_MORE, REMAINDER, PARSER = '?', '*', '+', '...', 'A...'


class ArgumentError(Exception):
    def __init__(self, argument, message):
        self.argument, self.message = argument, message
        name = None if argument is None else argument._shown()
        super().__init__(message if name is None else f'argument {name}: {message}')


class ArgumentTypeError(Exception):
    pass


class Namespace:
    def __init__(self, **named):
        self.__dict__.update(named)

    def __eq__(self, other):
        return isinstance(other, Namespace) and self.__dict__ == other.__dict__

    def __contains__(self, key):
        return key in self.__dict__

    def __repr__(self):
        return f"Namespace({', '.join([f'{name}={value!r}' for name, value in self.__dict__.items()])})"


class HelpFormatter:
    width = 78
    most = 24
    keeps_lines = False
    shows_defaults = False


class RawDescriptionHelpFormatter(HelpFormatter):
    keeps_lines = True


class RawTextHelpFormatter(RawDescriptionHelpFormatter):
    pass


class ArgumentDefaultsHelpFormatter(HelpFormatter):
    shows_defaults = True


class Action:
    needs_value = True

    def __init__(self, option_strings, dest, nargs=None, const=None, default=None, type=None,
                 choices=None, required=False, help=None, metavar=None, **more):
        self.option_strings, self.dest, self.nargs, self.const = option_strings, dest, nargs, const
        self.default, self.type, self.choices, self.required = default, type, choices, required
        self.help, self.metavar = help, metavar
        if not self.needs_value:
            self.nargs = 0
        for name, value in more.items():
            setattr(self, name, value)

    def _shown(self):
        if self.option_strings:
            return '/'.join(self.option_strings)
        if self.metavar is not None or self.dest == SUPPRESS:
            return self._name() if self.metavar is not None or self.choices is not None else None
        return self.dest

    def _name(self):
        if self.metavar is not None:
            return self.metavar if isinstance(self.metavar, str) else self.metavar[0]
        if self.choices is not None:
            return '{' + ','.join([str(one) for one in self.choices]) + '}'
        return self.dest.upper() if self.option_strings else self.dest

    def _values(self):
        """What to show for the values."""
        name = self._name()
        count = self.nargs
        if isinstance(self.metavar, tuple):
            return ' '.join(self.metavar)
        if count is None:
            return name
        if count == '?':
            return f'[{name}]'
        if count == '*':
            return f'[{name} ...]'
        if count == '+':
            return f'{name} [{name} ...]'
        if count == '...':
            return '...'
        if count == PARSER:
            return f'{name} ...'
        return ' '.join([name] * count)

    def __call__(self, parser, namespace, values, option_string=None):
        raise NotImplementedError('.__call__() not defined')


class _Store(Action):
    def __call__(self, parser, namespace, values, option_string=None):
        setattr(namespace, self.dest, values)


class _StoreConst(Action):
    needs_value = False

    def __call__(self, parser, namespace, values, option_string=None):
        setattr(namespace, self.dest, self.const)


class _StoreTrue(_StoreConst):
    def __init__(self, option_strings, dest, default=False, **named):
        super().__init__(option_strings, dest, const=True, default=default, **named)


class _StoreFalse(_StoreConst):
    def __init__(self, option_strings, dest, default=True, **named):
        super().__init__(option_strings, dest, const=False, default=default, **named)


class BooleanOptionalAction(Action):
    needs_value = False

    def __init__(self, option_strings, dest, **named):
        option_strings = [text for one in option_strings
                          for text in ([one, '--no-' + one[2:]] if one.startswith('--') else [one])]
        super().__init__(option_strings, dest, **named)

    def __call__(self, parser, namespace, values, option_string=None):
        setattr(namespace, self.dest, not option_string.startswith('--no-'))


class _Append(Action):
    def __call__(self, parser, namespace, values, option_string=None):
        items = list(getattr(namespace, self.dest, None) or [])
        items.append(values if self.needs_value else self.const)
        setattr(namespace, self.dest, items)


class _AppendConst(_Append):
    needs_value = False


class _Extend(Action):
    def __call__(self, parser, namespace, values, option_string=None):
        setattr(namespace, self.dest, list(getattr(namespace, self.dest, None) or []) + list(values))


class _Count(Action):
    needs_value = False

    def __call__(self, parser, namespace, values, option_string=None):
        setattr(namespace, self.dest, (getattr(namespace, self.dest, None) or 0) + 1)


class _Help(Action):
    needs_value = False

    def __call__(self, parser, namespace, values, option_string=None):
        parser.print_help()
        parser.exit()


class _Version(Action):
    needs_value = False

    def __call__(self, parser, namespace, values, option_string=None):
        print(self.version % {'prog': parser.prog})
        parser.exit()


class _Parsers(Action):
    def __init__(self, option_strings, dest, prog='', parser_class=None, title=None, description=None, **named):
        named.pop('nargs', None)
        super().__init__(option_strings, dest, nargs=PARSER, **named)
        self.choices = {}
        self._prog, self._class = prog, parser_class
        self._helps = []

    def add_parser(self, name, *, help=None, aliases=(), **named):
        named.setdefault('prog', f'{self._prog} {name}')
        parser = self._class(**named)
        for one in (name, *aliases):
            self.choices[one] = parser
        if help is not None:
            shown = f"{name} ({', '.join(aliases)})" if aliases else name
            self._helps.append((shown, help))
        return parser

    def __call__(self, parser, namespace, values, option_string=None):
        name, *rest = values
        if self.dest != SUPPRESS:
            setattr(namespace, self.dest, name)
        own, more = self.choices[name].parse_known_args(rest)
        namespace.__dict__.update(own.__dict__)
        if more:
            namespace.__dict__.setdefault('_more', []).extend(more)


_ACTIONS = {None: _Store, 'store': _Store, 'store_const': _StoreConst, 'store_true': _StoreTrue,
            'store_false': _StoreFalse, 'append': _Append, 'append_const': _AppendConst,
            'extend': _Extend, 'count': _Count, 'help': _Help, 'version': _Version}


class _Container:
    def add_argument(self, *names, action=None, dest=None, **named):
        parser = self._parser
        if not isinstance(action, type):
            if action not in _ACTIONS:
                raise ValueError(f'unknown action "{action}"')
            action = _ACTIONS[action]
        is_option = bool(names) and names[0].startswith('-')
        if is_option:
            if dest is None:
                long = next((one for one in names if one.startswith('--')), names[0])
                dest = long.lstrip('-').replace('-', '_')
            options = list(names)
        else:
            dest = names[0] if names else dest
            options = []
            if named.get('nargs') not in ('?', '*', '...'):
                named.setdefault('required', True)
        if dest in parser._defaults and 'default' not in named:
            named['default'] = parser._defaults[dest]
        for one in options:
            if one in parser._options:
                raise ArgumentError(None, f'argument {"/".join(options)}: conflicting option string: {one}')
        if named.get('type') is not None and not callable(named['type']):
            raise ValueError(f"{named['type']!r} is not callable")
        one = action(options, dest, **named)
        for option in one.option_strings:
            parser._options[option] = one
        parser._actions.append(one)
        self._own.append(one)
        return one


class _Group(_Container):
    def __init__(self, parser, title=None, description=None):
        self._parser, self.title, self.description = parser, title, description
        self._own = []


class _Exclusive(_Container):
    def __init__(self, parser, container, required):
        self._parser, self.required = parser, required
        self._own = []
        self._container = container

    def add_argument(self, *names, **named):
        one = super().add_argument(*names, **named)
        self._container._own.append(one)
        return one


class ArgumentParser(_Container):
    def __init__(self, prog=None, usage=None, description=None, epilog=None, parents=(),
                 formatter_class=HelpFormatter, prefix_chars='-', fromfile_prefix_chars=None,
                 argument_default=None, conflict_handler='error', add_help=True, allow_abbrev=True,
                 exit_on_error=True, **more):
        self.prog = prog or _os.path.basename(_sys.argv[0] if _sys.argv else '') or 'python'
        self.usage, self.description, self.epilog = usage, description, epilog
        self.formatter_class = formatter_class
        self.allow_abbrev, self.exit_on_error = allow_abbrev, exit_on_error
        self._default = argument_default
        self._parser = self
        self._actions, self._own, self._options, self._defaults = [], [], {}, {}
        self._positionals = _Group(self, 'positional arguments')
        self._optionals = _Group(self, 'options')
        self._groups = [self._positionals, self._optionals]
        self._exclusive = []
        self._parsers = None
        if add_help:
            self.add_argument('-h', '--help', action='help', default=SUPPRESS, help='show this help message and exit')
        for parent in parents:
            for one in parent._actions:
                self._actions.append(one)
                self._own.append(one)
                for option in one.option_strings:
                    self._options[option] = one

    def add_argument_group(self, title=None, description=None):
        group = _Group(self, title, description)
        self._groups.append(group)
        return group

    def add_mutually_exclusive_group(self, *, required=False):
        group = _Exclusive(self, self, required)
        self._exclusive.append(group)
        return group

    def add_subparsers(self, *, dest=SUPPRESS, required=False, prog=None, parser_class=None, title=None,
                       description=None, help=None, metavar=None):
        if self._parsers is not None:
            raise ValueError('cannot have multiple subparser arguments')
        names = ' '.join([one._values() for one in self._actions if not one.option_strings])
        one = _Parsers([], dest, prog=prog or f'{self.prog} {names}'.rstrip(), parser_class=parser_class or type(self),
                       required=required, help=help, metavar=metavar)
        self._actions.append(one)
        if title or description:
            group = self.add_argument_group(title or 'subcommands', description)
            group._own.append(one)
        else:
            self._own.append(one)
        self._parsers = one
        return one

    def set_defaults(self, **named):
        self._defaults.update(named)
        for one in self._actions:
            if one.dest in named:
                one.default = named[one.dest]

    def get_default(self, dest):
        for one in self._actions:
            if one.dest == dest and one.default is not None:
                return one.default
        return self._defaults.get(dest)

    def parse_args(self, args=None, namespace=None):
        result, more = self.parse_known_args(args, namespace)
        if more:
            self.error(f"unrecognized arguments: {' '.join(more)}")
        return result

    parse_intermixed_args = parse_args

    def parse_known_args(self, args=None, namespace=None):
        args = _sys.argv[1:] if args is None else list(args)
        namespace = Namespace() if namespace is None else namespace
        for one in self._actions:
            if one.dest == SUPPRESS or one.default == SUPPRESS or hasattr(namespace, one.dest):
                continue
            default = self._default if one.default is None else one.default
            if default != SUPPRESS:
                setattr(namespace, one.dest, default)
        for name, value in self._defaults.items():
            if not hasattr(namespace, name):
                setattr(namespace, name, value)
        try:
            more = self._parse(args, namespace)
        except ArgumentError as error:
            if not self.exit_on_error:
                raise
            self.error(str(error))
        more += namespace.__dict__.pop('_more', [])
        return namespace, more

    def _find(self, text):
        """Returns the option for a text with its value, if it is one."""
        if not text.startswith('-') or text == '-':
            return None
        if text in self._options:
            return self._options[text], text, None
        if ' ' in text and '=' not in text:
            return None
        name, is_with, value = text.partition('=')
        value = value if is_with else None
        if name in self._options:
            return self._options[name], name, value
        if name.startswith('--'):
            if self.allow_abbrev:
                fits = [one for one in self._options if one.startswith(name)]
                if len(fits) > 1:
                    raise ArgumentError(None, f"ambiguous option: {text} could match {', '.join(fits)}")
                if fits:
                    return self._options[fits[0]], fits[0], value
        elif text[:2] in self._options:
            return self._options[text[:2]], text[:2], text[2:]
        try:
            float(text)
            if not any(one[1:2].isdigit() for one in self._options):
                return None
        except ValueError:
            pass
        return None, text, None

    def _parse(self, args, namespace):
        waiting = [one for one in self._actions if not one.option_strings]
        kinds, all_plain = [], False
        for text in args:
            if all_plain:
                kinds.append('A')
            elif text == '--':
                kinds.append('-')
                all_plain = True
            else:
                kinds.append('O' if self._find(text) else 'A')
        seen, more, at = set(), [], 0
        exclusive = {}

        def do(one, values, option=None):
            seen.add(one)
            for group in self._exclusive:
                if one in group._own:
                    other = exclusive.get(id(group))
                    if other is not None and other is not one:
                        raise ArgumentError(one, f'not allowed with argument {other._shown()}')
                    exclusive[id(group)] = one
            one(self, namespace, self._convert(one, values), option)

        def take_plain():
            nonlocal at
            free = 0
            while at + free < len(args) and kinds[at + free] != 'O':
                free += 1
            texts = [one for one, kind in zip(args[at:at + free], kinds[at:]) if kind != '-']
            has_rest = at + free < len(args)
            for place, one in enumerate(list(waiting)):
                if one.nargs in (PARSER, REMAINDER):
                    if one.nargs == PARSER and not texts:
                        break
                    rest = texts + args[at + free:]
                    at = len(args)
                    waiting.remove(one)
                    do(one, rest)
                    return
                least = sum([self._least(other) for other in waiting[1:]])
                count = self._count(one, max(len(texts) - least, 0) if len(texts) >= least else len(texts))
                if count is None or count == 0 and has_rest and one.nargs in ('?', '*'):
                    break
                waiting.remove(one)
                if count or one.nargs == '*' or one.nargs == '?':
                    if count:
                        do(one, texts[:count])
                    texts = texts[count:]
            more.extend(texts)
            at += free
        while at < len(args):
            if kinds[at] != 'O':
                take_plain()
                continue
            one, name, value = self._find(args[at])
            at += 1
            if one is None:
                more.append(name)
                continue
            if value is not None:
                if one.nargs == 0:
                    if name.startswith('--') or not value:
                        raise ArgumentError(one, f'ignored explicit argument {value!r}')
                    # Several short options in one.
                    do(one, [], name)
                    args.insert(at, '-' + value)
                    kinds.insert(at, 'O')
                    if '-' + value[0] not in self._options:
                        raise ArgumentError(one, f'ignored explicit argument {value!r}')
                    continue
                do(one, [value], name)
                continue
            free = 0
            while at + free < len(args) and kinds[at + free] == 'A':
                free += 1
            if one.nargs == REMAINDER:
                free = len(args) - at
            count = self._count(one, free)
            if count is None:
                needed = {None: 'expected one argument', '+': 'expected at least one argument'}
                number = f"expected {one.nargs} argument{'' if one.nargs == 1 else 's'}"
                raise ArgumentError(one, needed.get(one.nargs, number))
            do(one, args[at:at + count], name)
            at += count
        if waiting:
            take_plain()
        missing = [one for one in self._actions if one.required and one not in seen]
        if missing:
            names = ', '.join([str(one._shown()) for one in missing])
            raise ArgumentError(None, f'the following arguments are required: {names}')
        for group in self._exclusive:
            if group.required and id(group) not in exclusive:
                names = ' '.join([one._shown() for one in group._own])
                raise ArgumentError(None, f'one of the arguments {names} is required')
        for one in self._actions:
            if one not in seen and isinstance(one.default, str) and one.type is not None \
                    and getattr(namespace, one.dest, None) == one.default:
                setattr(namespace, one.dest, self._value(one, one.default))
            elif one not in seen and one.nargs == '*' and not one.option_strings and one.default is None:
                setattr(namespace, one.dest, [])
        return more

    def _least(self, one):
        return {None: 1, '?': 0, '*': 0, '+': 1, REMAINDER: 0, PARSER: 1}.get(one.nargs, one.nargs)

    def _count(self, one, free):
        """How many of the free texts an argument takes."""
        if one.nargs is None:
            return 1 if free else None
        if one.nargs == '?':
            return min(free, 1)
        if one.nargs in ('*', REMAINDER):
            return free
        if one.nargs == '+':
            return free or None
        return one.nargs if free >= one.nargs else None

    def _value(self, one, text):
        if one.type is None:
            return text
        try:
            return one.type(text)
        except ArgumentTypeError as error:
            raise ArgumentError(one, str(error)) from None
        except (TypeError, ValueError):
            name = getattr(one.type, '__name__', repr(one.type))
            raise ArgumentError(one, f'invalid {name} value: {text!r}') from None

    def _convert(self, one, texts):
        if one.nargs == 0:
            return []
        if one.nargs == PARSER:
            checked, values = texts[:1], texts
        elif one.nargs == REMAINDER:
            return texts
        else:
            checked = values = [self._value(one, text) for text in texts]
        if one.choices is not None:
            for value in checked:
                if value not in one.choices:
                    names = ', '.join([repr(choice) for choice in one.choices])
                    raise ArgumentError(one, f'invalid choice: {value!r} (choose from {names})')
        if one.nargs is None:
            return values[0]
        if one.nargs == '?':
            return values[0] if values else one.const
        return values

    def format_usage(self):
        if self.usage is not None:
            return f"usage: {self.usage % {'prog': self.prog}}\n"

        def one_option(one):
            text = one.option_strings[0]
            if isinstance(one, BooleanOptionalAction):
                text = ' | '.join(one.option_strings)
            return text if one.nargs == 0 else f'{text} {one._values()}'
        parts, done = [], set()
        for one in self._actions:
            if not one.option_strings or one.help == SUPPRESS or one in done:
                continue
            group = next((group for group in self._exclusive if one in group._own), None)
            if group is not None:
                done.update(group._own)
                text = ' | '.join([one_option(own) for own in group._own])
                parts.append(f'({text})' if group.required else f'[{text}]')
            else:
                parts.append(one_option(one) if one.required else f'[{one_option(one)}]')
        plain = [one._values() for one in self._actions if not one.option_strings and one.help != SUPPRESS]
        start = f'usage: {self.prog}'
        text = ' '.join([start, *parts, *plain])
        if len(text) <= HelpFormatter.width:
            return text + '\n'
        indent = ' ' * (len(start) + 1)
        lines = []
        for group in (parts, plain):
            line = ''
            for part in group:
                if line and len(indent) + len(line) + 1 + len(part) > HelpFormatter.width:
                    lines.append(line)
                    line = ''
                line += (' ' if line else '') + part
            if line:
                lines.append(line)
        return f'{start} ' + ('\n' + indent).join(lines) + '\n'

    def format_help(self):
        import textwrap
        style = self.formatter_class
        width, most = HelpFormatter.width, HelpFormatter.most

        def paragraph(text):
            text = text % {'prog': self.prog} if '%(prog)' in text else text
            return text.rstrip('\n') + '\n' if style.keeps_lines else textwrap.fill(' '.join(text.split()), width) + '\n'

        def about(one):
            text = one.help or ''
            if style.shows_defaults and '%(default)' not in text and one.default not in (None, SUPPRESS) \
                    and one.option_strings:
                text += ' (default: %(default)s)'
            names = dict(one.__dict__, prog=self.prog)
            if names.get('choices') is not None:
                names['choices'] = ', '.join([str(choice) for choice in names['choices']])
            if names.get('type') is not None:
                names['type'] = getattr(names['type'], '__name__', names['type'])
            return text % names if '%' in text else text
        sections = [self.format_usage()]
        if self.description:
            sections.append(paragraph(self.description))
        rows = []
        grouped = [one for group in self._groups for one in group._own]
        for group in self._groups:
            own = list(group._own)
            if group is self._positionals:
                own = [one for one in self._own if not one.option_strings and one not in grouped]
            elif group is self._optionals:
                own = [one for one in self._own if one.option_strings and one not in grouped]
            lines = []
            for one in own:
                if one.help == SUPPRESS:
                    continue
                if one.option_strings:
                    name = ', '.join(one.option_strings) + ('' if one.nargs == 0 else f' {one._values()}')
                else:
                    name = one._name()
                lines.append((2, name, about(one)))
                for name, text in getattr(one, '_helps', ()):
                    lines.append((4, name, text))
            if lines:
                rows.append((group.title, group.description, lines))
        longest = max([indent + len(name) + 2 for _, _, lines in rows for indent, name, _ in lines], default=0)
        column = min(longest, most)
        for title, description, lines in rows:
            text = f'{title}:\n'
            if description:
                text += textwrap.indent(paragraph(description), '  ') + '\n'
            for indent, name, help in lines:
                start = ' ' * indent + name
                if not help:
                    text += start + '\n'
                    continue
                if isinstance(style, type) and issubclass(style, RawTextHelpFormatter):
                    parts = help.splitlines()
                else:
                    parts = textwrap.wrap(' '.join(help.split()), max(width - column, 11))
                if len(start) + 2 > column:
                    text += start + '\n'
                else:
                    text += start.ljust(column) + parts.pop(0) + '\n'
                for part in parts:
                    text += ' ' * column + part + '\n'
            sections.append(text)
        if self.epilog:
            sections.append(paragraph(self.epilog))
        return '\n'.join(sections)

    def print_usage(self, file=None): (file or _sys.stdout).write(self.format_usage())
    def print_help(self, file=None): (file or _sys.stdout).write(self.format_help())

    def exit(self, status=0, message=None):
        if message:
            _sys.stderr.write(message)
        _sys.exit(status)

    def error(self, message):
        self.print_usage(_sys.stderr)
        self.exit(2, f'{self.prog}: error: {message}\n')


class FileType:
    def __init__(self, mode='r', bufsize=-1, encoding=None, errors=None):
        self._mode = mode

    def __call__(self, string):
        if string == '-':
            return _sys.stdin if 'r' in self._mode else _sys.stdout
        try:
            return open(string, self._mode)
        except OSError as error:
            raise ArgumentTypeError(f"can't open '{string}': {error}")

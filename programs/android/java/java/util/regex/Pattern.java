package java.util.regex;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** Finds texts that have a certain form. Each part of a pattern tries what comes next itself. */
public final class Pattern implements java.io.Serializable {
    public static final int UNIX_LINES = 1;
    public static final int CASE_INSENSITIVE = 2;
    public static final int COMMENTS = 4;
    public static final int MULTILINE = 8;
    public static final int LITERAL = 16;
    public static final int DOTALL = 32;
    public static final int UNICODE_CASE = 64;

    /** A part of a pattern. Gives the end of the whole match, or -1. */
    private abstract static class Node {
        Node next;

        abstract int match(Matcher m, int i);
    }

    private interface Letters {
        boolean has(int letter);
    }

    private static class End extends Node {
        boolean isWhole;

        @Override
        int match(Matcher m, int i) {
            return isWhole && i != m.text.length() ? -1 : i;
        }
    }

    private static class One extends Node {
        final Letters letters;

        One(Letters letters) {
            this.letters = letters;
        }

        int step(Matcher m, int i) {
            if (i >= m.text.length()) {
                return -1;
            }
            int letter = Character.codePointAt(m.text, i);
            return letters.has(letter) ? i + Character.charCount(letter) : -1;
        }

        @Override
        int match(Matcher m, int i) {
            int end = step(m, i);
            return end < 0 ? -1 : next.match(m, end);
        }
    }

    /** One letter many times, which needs no call for each. */
    private static class Many extends Node {
        final One one;
        final int least;
        final int most;
        final int kind;

        Many(One one, int least, int most, int kind) {
            this.one = one;
            this.least = least;
            this.most = most;
            this.kind = kind;
        }

        @Override
        int match(Matcher m, int i) {
            int place = i;
            int count = 0;
            int[] places = new int[8];
            while (count < most) {
                if (kind == '?' && count >= least) {
                    int end = next.match(m, place);
                    if (end >= 0) {
                        return end;
                    }
                }
                int end = one.step(m, place);
                if (end < 0) {
                    break;
                }
                if (count == places.length) {
                    places = java.util.Arrays.copyOf(places, count * 2);
                }
                places[count++] = place;
                place = end;
            }
            if (count < least) {
                return -1;
            }
            int end = next.match(m, place);
            while (end < 0 && kind == 0 && count > least) {
                end = next.match(m, places[--count]);
            }
            return end;
        }
    }

    private static class Loop extends Node {
        Node body;
        int least;
        int most;
        int kind;
        int count;
        int last = -1;

        @Override
        int match(Matcher m, int i) {
            int oldCount = count;
            int oldLast = last;
            boolean canRepeat = count < most && !(count >= least && last == i);
            int end = -1;
            if (kind == '?' && count >= least) {
                end = leave(m, i);
            }
            if (end < 0 && canRepeat) {
                count = oldCount + 1;
                last = i;
                end = body.match(m, i);
                count = oldCount;
                last = oldLast;
            }
            if (end < 0 && kind != '?' && count >= least) {
                end = leave(m, i);
            }
            return end;
        }

        /** The loop can start again behind itself, if it is in another one. */
        private int leave(Matcher m, int i) {
            int oldCount = count;
            int oldLast = last;
            count = 0;
            last = -1;
            int end = next.match(m, i);
            count = oldCount;
            last = oldLast;
            return end;
        }
    }

    private static class Choice extends Node {
        final List<Node> all = new ArrayList<>();

        @Override
        int match(Matcher m, int i) {
            for (Node node : all) {
                int end = node.match(m, i);
                if (end >= 0) {
                    return end;
                }
            }
            return -1;
        }
    }

    /** Remembers where a group starts or ends. */
    private static class Mark extends Node {
        final int place;

        Mark(int place) {
            this.place = place;
        }

        @Override
        int match(Matcher m, int i) {
            int old = m.groups[place];
            m.groups[place] = i;
            int end = next.match(m, i);
            if (end < 0) {
                m.groups[place] = old;
            }
            return end;
        }
    }

    private static class Again extends Node {
        final int group;
        final boolean ignoresCase;

        Again(int group, boolean ignoresCase) {
            this.group = group;
            this.ignoresCase = ignoresCase;
        }

        @Override
        int match(Matcher m, int i) {
            int start = m.groups[group * 2];
            int length = m.groups[group * 2 + 1] - start;
            boolean isSame = start >= 0 && m.text.toString().regionMatches(ignoresCase, i, m.text.toString(), start,
                    length);
            return isSame ? next.match(m, i + length) : -1;
        }
    }

    /** Looks at a place without going on. */
    private static class Look extends Node {
        final Node body;
        final boolean isWanted;
        final boolean isBack;

        Look(Node body, boolean isWanted, boolean isBack) {
            this.body = body;
            this.isWanted = isWanted;
            this.isBack = isBack;
        }

        @Override
        int match(Matcher m, int i) {
            boolean isThere = !isBack && body.match(m, i) >= 0;
            for (int start = i; isBack && !isThere && start >= 0; start--) {
                isThere = body.match(m, start) == i;
            }
            return isThere == isWanted ? next.match(m, i) : -1;
        }
    }

    private static class Edge extends Node {
        final char kind;
        final boolean hasLines;

        Edge(char kind, boolean hasLines) {
            this.kind = kind;
            this.hasLines = hasLines;
        }

        private static boolean isWord(CharSequence text, int i) {
            return i >= 0 && i < text.length() && (Character.isLetterOrDigit(text.charAt(i)) || text.charAt(i) == '_');
        }

        @Override
        int match(Matcher m, int i) {
            int length = m.text.length();
            boolean isRight;
            switch (kind) {
                case '^':
                    isRight = i == 0 || (hasLines && m.text.charAt(i - 1) == '\n');
                    break;
                case '$':
                    isRight = i == length || (m.text.charAt(i) == '\n' && (hasLines || i == length - 1));
                    break;
                case 'z':
                    isRight = i == length;
                    break;
                case 'b':
                    isRight = isWord(m.text, i - 1) != isWord(m.text, i);
                    break;
                default:
                    isRight = isWord(m.text, i - 1) == isWord(m.text, i);
                    break;
            }
            return isRight ? next.match(m, i) : -1;
        }
    }

    private final String pattern;
    private int flags;
    private int place;
    private final Node first;
    private final End end = new End();
    int groupCount;
    final Map<String, Integer> names = new HashMap<>();

    private Pattern(String pattern, int flags) {
        this.pattern = pattern;
        this.flags = flags;
        if ((flags & LITERAL) != 0) {
            Node node = end;
            for (int i = pattern.length() - 1; i >= 0; i--) {
                Node letter = new One(same(pattern.charAt(i)));
                letter.next = node;
                node = letter;
            }
            first = node;
            return;
        }
        first = choice(end);
        if (place < pattern.length()) {
            throw wrong("Unmatched closing ')'");
        }
    }

    public static Pattern compile(String pattern) {
        return new Pattern(pattern, 0);
    }

    public static Pattern compile(String pattern, int flags) {
        return new Pattern(pattern, flags);
    }

    public static boolean matches(String pattern, CharSequence text) {
        return compile(pattern).matcher(text).matches();
    }

    public static String quote(String text) {
        return "\\Q" + text + "\\E";
    }

    public Matcher matcher(CharSequence text) {
        return new Matcher(this, text);
    }

    public String pattern() {
        return pattern;
    }

    public int flags() {
        return flags;
    }

    @Override
    public String toString() {
        return pattern;
    }

    synchronized int match(Matcher matcher, int start, boolean isWhole) {
        end.isWhole = isWhole;
        return first.match(matcher, start);
    }

    public String[] split(CharSequence text) {
        return split(text, 0);
    }

    public String[] split(CharSequence text, int most) {
        List<String> parts = new ArrayList<>();
        Matcher matcher = matcher(text);
        int start = 0;
        while (matcher.find() && (most <= 0 || parts.size() < most - 1)) {
            if (matcher.end() == 0 || matcher.start() == matcher.end() && matcher.start() >= text.length()) {
                continue;
            }
            parts.add(text.subSequence(start, matcher.start()).toString());
            start = matcher.end();
        }
        parts.add(text.subSequence(start, text.length()).toString());
        while (most == 0 && parts.size() > 1 && parts.get(parts.size() - 1).isEmpty()) {
            parts.remove(parts.size() - 1);
        }
        return parts.toArray(new String[0]);
    }

    private PatternSyntaxException wrong(String message) {
        return new PatternSyntaxException(message, pattern, place);
    }

    private boolean isNext(String text) {
        if (!pattern.startsWith(text, place)) {
            return false;
        }
        place += text.length();
        return true;
    }

    private Node choice(Node after) {
        Choice choice = new Choice();
        do {
            choice.all.add(sequence(after));
        } while (isNext("|"));
        return choice.all.size() == 1 ? choice.all.get(0) : choice;
    }

    private Node sequence(Node after) {
        List<Node[]> parts = new ArrayList<>();
        while (place < pattern.length() && pattern.charAt(place) != '|' && pattern.charAt(place) != ')') {
            char letter = pattern.charAt(place);
            if ((flags & COMMENTS) != 0 && (Character.isWhitespace(letter) || letter == '#')) {
                int line = pattern.indexOf('\n', place);
                place = letter != '#' ? place + 1 : line < 0 ? pattern.length() : line;
                continue;
            }
            if (isNext("\\Q")) {
                int stop = pattern.indexOf("\\E", place);
                stop = stop < 0 ? pattern.length() : stop;
                for (; place < stop; place++) {
                    Node one = new One(same(pattern.charAt(place)));
                    parts.add(new Node[] {one, one});
                }
                isNext("\\E");
                continue;
            }
            Node[] part = repeat(atom());
            if (part != null) {
                parts.add(part);
            }
        }
        Node node = after;
        for (int i = parts.size() - 1; i >= 0; i--) {
            parts.get(i)[1].next = node;
            node = parts.get(i)[0];
        }
        return node;
    }

    /** Reads what says how often a part comes. */
    private Node[] repeat(Node[] part) {
        Node[] result = part;
        while (result != null && place < pattern.length()) {
            int least;
            int most = Integer.MAX_VALUE;
            if (isNext("*")) {
                least = 0;
            } else if (isNext("+")) {
                least = 1;
            } else if (isNext("?")) {
                least = 0;
                most = 1;
            } else if (isNext("{")) {
                int stop = pattern.indexOf('}', place);
                if (stop < 0) {
                    throw wrong("Unclosed counted closure");
                }
                String[] numbers = pattern.substring(place, stop).split(",", 2);
                least = Integer.parseInt(numbers[0].trim());
                most = numbers.length == 1 ? least : numbers[1].trim().isEmpty() ? most
                        : Integer.parseInt(numbers[1].trim());
                place = stop + 1;
            } else {
                break;
            }
            int kind = isNext("?") ? '?' : isNext("+") ? '+' : 0;
            if (result[0] instanceof One && result[0] == result[1]) {
                Node many = new Many((One) result[0], least, most, kind);
                result = new Node[] {many, many};
            } else {
                Loop loop = new Loop();
                loop.body = result[0];
                loop.least = least;
                loop.most = most;
                loop.kind = kind;
                result[1].next = loop;
                result = new Node[] {loop, loop};
            }
        }
        return result;
    }

    /** The first and last node of one part, or null if it only changes how others work. */
    private Node[] atom() {
        char letter = pattern.charAt(place);
        if (letter == '(') {
            place++;
            return group();
        }
        Node node;
        if (letter == '^' || letter == '$') {
            place++;
            node = new Edge(letter, (flags & MULTILINE) != 0);
        } else if (letter == '\\' && place + 1 < pattern.length()
                && "bBAzZG".indexOf(pattern.charAt(place + 1)) >= 0) {
            char kind = pattern.charAt(place + 1);
            place += 2;
            node = new Edge(kind == 'A' ? '^' : kind == 'Z' ? '$' : kind, false);
        } else if (letter == '\\' && place + 1 < pattern.length() && pattern.charAt(place + 1) >= '1'
                && pattern.charAt(place + 1) <= '9') {
            node = new Again(pattern.charAt(place + 1) - '0', (flags & CASE_INSENSITIVE) != 0);
            place += 2;
        } else if ("*+?".indexOf(letter) >= 0) {
            throw wrong("Dangling meta character '" + letter + "'");
        } else {
            node = new One(letters());
        }
        return new Node[] {node, node};
    }

    private Node[] group() {
        int old = flags;
        Node start;
        Node stop;
        if (isNext("?=") || isNext("?!") || isNext("?<=") || isNext("?<!")) {
            boolean isWanted = pattern.charAt(place - 1) == '=';
            boolean isBack = pattern.charAt(place - 2) == '<';
            Node body = choice(new End());
            start = new Look(body, isWanted, isBack);
            stop = start;
        } else if (isNext("?:") || isNext("?>")) {
            stop = new Join();
            start = choice(stop);
        } else if (isNext("?<")) {
            int end = pattern.indexOf('>', place);
            names.put(pattern.substring(place, end), groupCount + 1);
            place = end + 1;
            return capture(old);
        } else if (isNext("?")) {
            boolean isOn = true;
            for (; place < pattern.length() && ":)".indexOf(pattern.charAt(place)) < 0; place++) {
                int flag = "d i x m   s".indexOf(pattern.charAt(place));
                int bit = pattern.charAt(place) == 'i' ? CASE_INSENSITIVE : pattern.charAt(place) == 'm' ? MULTILINE
                        : pattern.charAt(place) == 's' ? DOTALL : pattern.charAt(place) == 'x' ? COMMENTS : 0;
                isOn = pattern.charAt(place) == '-' ? false : isOn;
                flags = isOn ? flags | bit : flags & ~bit;
            }
            if (isNext(")")) {
                return null;
            }
            place++;
            stop = new Join();
            start = choice(stop);
        } else {
            return capture(old);
        }
        return close(start, stop, old);
    }

    private Node[] capture(int old) {
        int number = ++groupCount;
        Node start = new Mark(number * 2);
        Node stop = new Mark(number * 2 + 1);
        start.next = choice(stop);
        return close(start, stop, old);
    }

    private Node[] close(Node start, Node stop, int old) {
        if (!isNext(")")) {
            throw wrong("Unclosed group");
        }
        flags = old;
        return new Node[] {start, stop};
    }

    /** Does nothing, but is one place for the end of several ways. */
    private static class Join extends Node {
        @Override
        int match(Matcher m, int i) {
            return next.match(m, i);
        }
    }

    private Letters same(int letter) {
        if ((flags & CASE_INSENSITIVE) == 0) {
            return other -> other == letter;
        }
        int lower = Character.toLowerCase(letter);
        return other -> other == letter || Character.toLowerCase(other) == lower;
    }

    /** What one letter can be. */
    private Letters letters() {
        int letter = pattern.codePointAt(place);
        place += Character.charCount(letter);
        if (letter == '.') {
            boolean hasAll = (flags & DOTALL) != 0;
            return other -> hasAll || (other != '\n' && other != '\r');
        }
        if (letter == '[') {
            return set();
        }
        return letter == '\\' ? escape() : same(letter);
    }

    private Letters escape() {
        if (place >= pattern.length()) {
            throw wrong("Unexpected internal error");
        }
        char letter = pattern.charAt(place++);
        switch (letter) {
            case 'd':
                return other -> other >= '0' && other <= '9';
            case 'D':
                return other -> other < '0' || other > '9';
            case 'w':
                return other -> isWord(other);
            case 'W':
                return other -> !isWord(other);
            case 's':
                return other -> isSpace(other);
            case 'S':
                return other -> !isSpace(other);
            case 'h':
                return other -> other == ' ' || other == '\t' || other == 0xa0;
            case 'R':
                return other -> other == '\n' || other == '\r';
            case 'n':
                return same('\n');
            case 'r':
                return same('\r');
            case 't':
                return same('\t');
            case 'f':
                return same('\f');
            case '0':
                return same(0);
            case 'x':
            case 'u':
                int length = letter == 'x' ? 2 : 4;
                int value = Integer.parseInt(pattern.substring(place, place + length), 16);
                place += length;
                return same(value);
            case 'p':
            case 'P':
                String name = pattern.substring(place, place + 1);
                if (name.equals("{")) {
                    int end = pattern.indexOf('}', place);
                    name = pattern.substring(place + 1, end);
                    place = end;
                }
                place++;
                Letters named = named(name);
                return letter == 'p' ? named : other -> !named.has(other);
            default:
                return same(letter);
        }
    }

    private static boolean isWord(int letter) {
        return (letter >= 'a' && letter <= 'z') || (letter >= 'A' && letter <= 'Z')
                || (letter >= '0' && letter <= '9') || letter == '_';
    }

    private static boolean isSpace(int letter) {
        return letter == ' ' || (letter >= 9 && letter <= 13);
    }

    private Letters named(String name) {
        switch (name.startsWith("Is") ? name.substring(2) : name) {
            case "L":
            case "Alpha":
            case "Alphabetic":
                return Character::isLetter;
            case "Lu":
            case "Upper":
            case "Uppercase":
                return Character::isUpperCase;
            case "Ll":
            case "Lower":
            case "Lowercase":
                return Character::isLowerCase;
            case "N":
            case "Nd":
            case "Digit":
                return Character::isDigit;
            case "Alnum":
                return Character::isLetterOrDigit;
            case "Z":
            case "Zs":
            case "Space":
            case "White_Space":
                return Character::isWhitespace;
            case "ASCII":
                return other -> other < 128;
            case "P":
            case "Punct":
            case "Punctuation":
                return other -> other > 32 && other != 127 && !Character.isLetterOrDigit(other)
                        && !Character.isWhitespace(other);
            case "M":
            case "Mn":
                return other -> other >= 0x300 && other < 0x370;
            default:
                throw wrong("Unknown character property name {" + name + "}");
        }
    }

    private Letters set() {
        boolean isTurned = isNext("^");
        Letters all = other -> false;
        boolean isFirst = true;
        while (isFirst || !isNext("]")) {
            if (place >= pattern.length()) {
                throw wrong("Unclosed character class");
            }
            isFirst = false;
            Letters before = all;
            if (isNext("&&")) {
                Letters rest = isNext("[") ? set() : rest();
                all = other -> before.has(other) && rest.has(other);
                continue;
            }
            Letters part;
            int start = pattern.codePointAt(place);
            if (isNext("[")) {
                part = set();
            } else {
                boolean isEscape = start == '\\';
                part = letters();
                int from = isEscape ? single(part) : start;
                if (from >= 0 && place + 1 < pattern.length() && pattern.charAt(place) == '-'
                        && pattern.charAt(place + 1) != ']' && pattern.charAt(place + 1) != '[') {
                    place++;
                    int end = pattern.codePointAt(place);
                    Letters last = letters();
                    int to = end == '\\' ? single(last) : end;
                    part = range(from, to);
                } else if (!isEscape) {
                    part = same(start);
                }
            }
            Letters one = part;
            all = other -> before.has(other) || one.has(other);
        }
        Letters result = all;
        return isTurned ? other -> !result.has(other) : result;
    }

    /** What is left of a set behind "&&". */
    private Letters rest() {
        Letters rest = set();
        place--;
        return rest;
    }

    private Letters range(int from, int to) {
        if ((flags & CASE_INSENSITIVE) == 0) {
            return other -> other >= from && other <= to;
        }
        return other -> (other >= from && other <= to)
                || (Character.toLowerCase(other) >= from && Character.toLowerCase(other) <= to)
                || (Character.toUpperCase(other) >= from && Character.toUpperCase(other) <= to);
    }

    /** The letter that an escape stands for, if that is only one. */
    private static int single(Letters letters) {
        int found = -1;
        for (int letter = 0; letter < 256; letter++) {
            if (letters.has(letter)) {
                if (found >= 0) {
                    return -1;
                }
                found = letter;
            }
        }
        return found;
    }
}


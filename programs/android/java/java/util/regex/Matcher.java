package java.util.regex;

public final class Matcher implements MatchResult {
    private final Pattern pattern;
    CharSequence text;
    /** The start and end of every group, or -1. */
    int[] groups;
    private boolean isFound;
    private int next;
    private int copied;

    Matcher(Pattern pattern, CharSequence text) {
        this.pattern = pattern;
        reset(text);
    }

    public Matcher reset() {
        isFound = false;
        next = 0;
        copied = 0;
        return this;
    }

    public Matcher reset(CharSequence text) {
        this.text = text;
        return reset();
    }

    private boolean tryAt(int place, boolean isWhole) {
        groups = new int[pattern.groupCount * 2 + 2];
        java.util.Arrays.fill(groups, -1);
        int end = pattern.match(this, place, isWhole);
        isFound = end >= 0;
        if (isFound) {
            groups[0] = place;
            groups[1] = end;
            next = end;
        }
        return isFound;
    }

    public boolean matches() {
        return tryAt(0, true);
    }

    public boolean lookingAt() {
        return tryAt(0, false);
    }

    public boolean find() {
        // An empty match must not be found again and again.
        int place = isFound && groups[0] == groups[1] ? next + 1 : next;
        for (; place <= text.length(); place++) {
            if (tryAt(place, false)) {
                return true;
            }
        }
        isFound = false;
        next = text.length() + 1;
        return false;
    }

    public boolean find(int start) {
        reset();
        next = start;
        return find();
    }

    private int place(int index) {
        if (!isFound) {
            throw new IllegalStateException("No match found");
        }
        if (index >= groups.length) {
            throw new IndexOutOfBoundsException("No group " + index / 2);
        }
        return groups[index];
    }

    @Override
    public int start() {
        return place(0);
    }

    @Override
    public int start(int group) {
        return place(group * 2);
    }

    @Override
    public int end() {
        return place(1);
    }

    @Override
    public int end(int group) {
        return place(group * 2 + 1);
    }

    @Override
    public String group() {
        return group(0);
    }

    @Override
    public String group(int group) {
        int start = place(group * 2);
        return start < 0 ? null : text.subSequence(start, groups[group * 2 + 1]).toString();
    }

    public String group(String name) {
        Integer group = pattern.names.get(name);
        if (group == null) {
            throw new IllegalArgumentException("No group with name <" + name + ">");
        }
        return group(group);
    }

    @Override
    public int groupCount() {
        return pattern.groupCount;
    }

    public boolean hitEnd() {
        return next >= text.length();
    }

    public MatchResult toMatchResult() {
        Matcher copy = new Matcher(pattern, text.toString());
        copy.groups = groups.clone();
        copy.isFound = isFound;
        return copy;
    }

    private void fill(StringBuilder to, String pattern) {
        for (int i = 0; i < pattern.length(); i++) {
            char letter = pattern.charAt(i);
            if (letter == '\\' && i + 1 < pattern.length()) {
                to.append(pattern.charAt(++i));
            } else if (letter == '$' && i + 1 < pattern.length()) {
                String value;
                if (pattern.charAt(i + 1) == '{') {
                    int end = pattern.indexOf('}', i);
                    value = group(pattern.substring(i + 2, end));
                    i = end;
                } else {
                    value = group(pattern.charAt(++i) - '0');
                }
                to.append(value == null ? "" : value);
            } else {
                to.append(letter);
            }
        }
    }

    public Matcher appendReplacement(StringBuffer to, String pattern) {
        StringBuilder text = new StringBuilder(this.text.subSequence(copied, start()));
        fill(text, pattern);
        to.append(text);
        copied = end();
        return this;
    }

    public StringBuffer appendTail(StringBuffer to) {
        return to.append(text.subSequence(copied, text.length()));
    }

    private String replace(String to, boolean isAll) {
        reset();
        StringBuilder result = new StringBuilder();
        int last = 0;
        while (find()) {
            result.append(text.subSequence(last, start()));
            fill(result, to);
            last = end();
            if (!isAll) {
                break;
            }
        }
        return result.append(text.subSequence(last, text.length())).toString();
    }

    public String replaceAll(String to) {
        return replace(to, true);
    }

    public String replaceFirst(String to) {
        return replace(to, false);
    }

    public static String quoteReplacement(String text) {
        return text.replace("\\", "\\\\").replace("$", "\\$");
    }
}

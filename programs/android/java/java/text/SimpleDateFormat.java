package java.text;

import java.util.Calendar;
import java.util.Date;
import java.util.Locale;

public class SimpleDateFormat extends DateFormat {
    private static final String[] MONTHS = {"January", "February", "March", "April", "May", "June", "July", "August",
        "September", "October", "November", "December"};
    private static final String[] DAYS = {"Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday",
        "Saturday"};

    private String pattern;

    public SimpleDateFormat() {
        this("M/d/yy h:mm a");
    }

    public SimpleDateFormat(String pattern) {
        this.pattern = pattern;
    }

    public SimpleDateFormat(String pattern, Locale locale) {
        this(pattern);
    }

    public String toPattern() {
        return pattern;
    }

    public void applyPattern(String pattern) {
        this.pattern = pattern;
    }

    private interface Piece {
        /** A letter that stands for something and how often it is there, or a plain text. */
        boolean take(char letter, int count, String plain);
    }

    private void walk(Piece piece) {
        for (int i = 0; i < pattern.length();) {
            char letter = pattern.charAt(i);
            int end = i + 1;
            if (letter == '\'') {
                StringBuilder plain = new StringBuilder();
                while (end < pattern.length()) {
                    if (pattern.charAt(end) == '\'') {
                        if (end + 1 >= pattern.length() || pattern.charAt(end + 1) != '\'') {
                            break;
                        }
                        end++;
                    }
                    plain.append(pattern.charAt(end++));
                }
                if (!piece.take('\0', 0, end == i + 1 ? "'" : plain.toString())) {
                    return;
                }
                i = end + 1;
                continue;
            }
            boolean stands = (letter >= 'a' && letter <= 'z') || (letter >= 'A' && letter <= 'Z');
            while (stands && end < pattern.length() && pattern.charAt(end) == letter) {
                end++;
            }
            if (!piece.take(stands ? letter : '\0', end - i, stands ? null : String.valueOf(letter))) {
                return;
            }
            i = end;
        }
    }

    private static int field(char letter) {
        switch (letter) {
            case 'y':
            case 'Y':
            case 'u':
                return Calendar.YEAR;
            case 'M':
            case 'L':
                return Calendar.MONTH;
            case 'd':
                return Calendar.DAY_OF_MONTH;
            case 'D':
                return Calendar.DAY_OF_YEAR;
            case 'E':
            case 'c':
                return Calendar.DAY_OF_WEEK;
            case 'a':
                return Calendar.AM_PM;
            case 'H':
            case 'k':
                return Calendar.HOUR_OF_DAY;
            case 'h':
            case 'K':
                return Calendar.HOUR;
            case 'm':
                return Calendar.MINUTE;
            case 's':
                return Calendar.SECOND;
            case 'S':
                return Calendar.MILLISECOND;
            case 'w':
                return Calendar.WEEK_OF_YEAR;
            case 'W':
                return Calendar.WEEK_OF_MONTH;
            case 'z':
            case 'Z':
            case 'X':
                return Calendar.ZONE_OFFSET;
            case 'G':
                return Calendar.ERA;
            default:
                throw new IllegalArgumentException("Illegal pattern character '" + letter + "'");
        }
    }

    @Override
    public StringBuffer format(Date date, StringBuffer to, FieldPosition place) {
        calendar.setTime(date);
        walk((letter, count, plain) -> {
            to.append(plain != null ? plain : show(letter, count));
            return true;
        });
        return to;
    }

    private String show(char letter, int count) {
        int value = calendar.get(field(letter));
        switch (letter) {
            case 'y':
            case 'Y':
            case 'u':
                value = count == 2 ? value % 100 : value;
                break;
            case 'M':
            case 'L':
                if (count >= 3) {
                    return count == 3 ? MONTHS[value].substring(0, 3) : MONTHS[value];
                }
                value++;
                break;
            case 'E':
            case 'c':
                return count <= 3 ? DAYS[value - 1].substring(0, 3) : DAYS[value - 1];
            case 'a':
                return value == 0 ? "AM" : "PM";
            case 'G':
                return "AD";
            case 'h':
                value = value == 0 ? 12 : value;
                break;
            case 'k':
                value = value == 0 ? 24 : value;
                break;
            case 'z':
                return calendar.getTimeZone().getID();
            case 'Z':
            case 'X':
                int minutes = Math.abs(value / 60000);
                if (letter == 'X' && value == 0) {
                    return "Z";
                }
                String between = letter == 'X' && count == 3 ? ":" : "";
                return (value < 0 ? "-" : "+") + fill(minutes / 60, 2) + between + fill(minutes % 60, 2);
            default:
                break;
        }
        return fill(value, count);
    }

    private static String fill(int value, int width) {
        String text = Integer.toString(value);
        return text.length() < width ? "0".repeat(width - text.length()) + text : text;
    }

    @Override
    public Date parse(String text, ParsePosition place) {
        int[] found = new int[Calendar.FIELD_COUNT];
        java.util.Arrays.fill(found, Integer.MIN_VALUE);
        int[] at = {place.getIndex()};
        walk((letter, count, plain) -> {
            boolean isRight = plain != null ? text.startsWith(plain, at[0]) : read(text, at, letter, count, found);
            if (plain != null && isRight) {
                at[0] += plain.length();
            } else if (!isRight) {
                place.setErrorIndex(at[0]);
            }
            return isRight;
        });
        if (place.getErrorIndex() >= 0) {
            return null;
        }
        place.setIndex(at[0]);
        Calendar result = (Calendar) calendar.clone();
        result.clear();
        int year = found[Calendar.YEAR];
        result.set(year == Integer.MIN_VALUE ? 1970 : year, Math.max(found[Calendar.MONTH], 0),
                found[Calendar.DAY_OF_MONTH] == Integer.MIN_VALUE ? 1 : found[Calendar.DAY_OF_MONTH]);
        int hour = Math.max(found[Calendar.HOUR_OF_DAY], 0);
        if (found[Calendar.HOUR] != Integer.MIN_VALUE) {
            hour = found[Calendar.HOUR] % 12 + (found[Calendar.AM_PM] == 1 ? 12 : 0);
        }
        result.add(Calendar.HOUR, hour);
        result.add(Calendar.MINUTE, Math.max(found[Calendar.MINUTE], 0));
        result.add(Calendar.SECOND, Math.max(found[Calendar.SECOND], 0));
        result.add(Calendar.MILLISECOND, Math.max(found[Calendar.MILLISECOND], 0));
        long time = result.getTimeInMillis();
        if (found[Calendar.ZONE_OFFSET] != Integer.MIN_VALUE) {
            time += calendar.getTimeZone().getRawOffset() - found[Calendar.ZONE_OFFSET];
        }
        return new Date(time);
    }

    private static boolean read(String text, int[] at, char letter, int count, int[] found) {
        int start = at[0];
        int field = field(letter);
        if ((letter == 'M' || letter == 'L') && count >= 3 || letter == 'E' || letter == 'a') {
            String[] names = letter == 'E' ? DAYS : letter == 'a' ? new String[] {"AM", "PM"} : MONTHS;
            for (int i = 0; i < names.length; i++) {
                for (int length : new int[] {names[i].length(), Math.min(3, names[i].length())}) {
                    if (text.regionMatches(true, start, names[i], 0, length)) {
                        found[field] = i;
                        at[0] += length;
                        return true;
                    }
                }
            }
            return false;
        }
        if (field == Calendar.ZONE_OFFSET) {
            if (text.startsWith("Z", start) || text.startsWith("GMT", start) || text.startsWith("UTC", start)) {
                found[field] = 0;
                at[0] += text.charAt(start) == 'Z' ? 1 : 3;
                return true;
            }
            int end = start + 1;
            while (end < text.length() && end < start + 6
                    && (Character.isDigit(text.charAt(end)) || text.charAt(end) == ':')) {
                end++;
            }
            String digits = end > text.length() ? "" : text.substring(start + 1, end).replace(":", "");
            if (digits.length() != 4 || "+-".indexOf(text.charAt(start)) < 0) {
                return false;
            }
            int minutes = Integer.parseInt(digits.substring(0, 2)) * 60 + Integer.parseInt(digits.substring(2));
            found[field] = (text.charAt(start) == '-' ? -minutes : minutes) * 60000;
            at[0] = end;
            return true;
        }
        int most = letter == 'y' && count != 2 ? 9 : letter == 'S' ? 3 : Math.max(count, 2);
        int end = start;
        while (end < text.length() && end < start + most && Character.isDigit(text.charAt(end))) {
            end++;
        }
        if (end == start) {
            return false;
        }
        int value = Integer.parseInt(text.substring(start, end));
        if (letter == 'M' || letter == 'L') {
            value--;
        } else if (letter == 'y' && count <= 2 && end - start == 2) {
            value += value < 50 ? 2000 : 1900;
        }
        found[field] = value;
        at[0] = end;
        return true;
    }
}

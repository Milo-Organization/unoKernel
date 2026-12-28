package java.util;

public class StringTokenizer implements Enumeration<Object> {
    private final String text;
    private final String between;
    private final boolean givesBetween;
    private int place;

    public StringTokenizer(String text) {
        this(text, " \t\n\r\f", false);
    }

    public StringTokenizer(String text, String between) {
        this(text, between, false);
    }

    public StringTokenizer(String text, String between, boolean givesBetween) {
        this.text = text;
        this.between = between;
        this.givesBetween = givesBetween;
    }

    private boolean isBetween(int index) {
        return between.indexOf(text.charAt(index)) >= 0;
    }

    public boolean hasMoreTokens() {
        while (!givesBetween && place < text.length() && isBetween(place)) {
            place++;
        }
        return place < text.length();
    }

    public String nextToken() {
        if (!hasMoreTokens()) {
            throw new NoSuchElementException();
        }
        int start = place++;
        if (!isBetween(start)) {
            while (place < text.length() && !isBetween(place)) {
                place++;
            }
        }
        return text.substring(start, place);
    }

    public int countTokens() {
        int before = place;
        int count = 0;
        while (hasMoreTokens()) {
            nextToken();
            count++;
        }
        place = before;
        return count;
    }

    @Override
    public boolean hasMoreElements() {
        return hasMoreTokens();
    }

    @Override
    public Object nextElement() {
        return nextToken();
    }
}

package java.text;

public class DecimalFormat extends NumberFormat {
    private String front = "";
    private String back = "";
    private int factor = 1;

    public DecimalFormat() {
        this("#,##0.###");
    }

    public DecimalFormat(String pattern) {
        applyPattern(pattern);
    }

    public DecimalFormat(String pattern, DecimalFormatSymbols symbols) {
        this(pattern);
    }

    public void applyPattern(String pattern) {
        String own = pattern.split(";")[0];
        int start = 0;
        while (start < own.length() && "#0,.".indexOf(own.charAt(start)) < 0) {
            start++;
        }
        int end = own.length();
        while (end > start && "#0,.".indexOf(own.charAt(end - 1)) < 0) {
            end--;
        }
        front = own.substring(0, start).replace("'", "");
        back = own.substring(end).replace("'", "");
        factor = (front + back).indexOf('%') >= 0 ? 100 : 1;
        String digits = own.substring(start, end);
        int point = digits.indexOf('.');
        String whole = point < 0 ? digits : digits.substring(0, point);
        String rest = point < 0 ? "" : digits.substring(point + 1);
        isGrouped = whole.indexOf(',') >= 0;
        leastWhole = count(whole);
        least = count(rest);
        most = rest.length();
    }

    private static int count(String digits) {
        int zeros = 0;
        for (int i = 0; i < digits.length(); i++) {
            zeros += digits.charAt(i) == '0' ? 1 : 0;
        }
        return zeros;
    }

    @Override
    public StringBuffer format(Object value, StringBuffer to, FieldPosition place) {
        double number = ((Number) value).doubleValue() * factor;
        if (Double.isNaN(number)) {
            return to.append("NaN");
        }
        if (Double.isInfinite(number)) {
            return to.append(number < 0 ? "-∞" : "∞");
        }
        boolean isWhole = value instanceof Long || value instanceof Integer;
        String digits = isWhole ? Long.toString(Math.abs(((Number) value).longValue() * factor))
                : String.format("%." + most + "f", Math.abs(number));
        int point = digits.indexOf('.');
        String whole = point < 0 ? digits : digits.substring(0, point);
        StringBuilder rest = new StringBuilder(point < 0 ? "" : digits.substring(point + 1));
        while (rest.length() > least && rest.charAt(rest.length() - 1) == '0') {
            rest.setLength(rest.length() - 1);
        }
        while (rest.length() < least) {
            rest.append('0');
        }
        whole = whole.equals("0") && leastWhole == 0 && rest.length() > 0 ? "" : whole;
        StringBuilder all = new StringBuilder(whole);
        while (all.length() < leastWhole) {
            all.insert(0, '0');
        }
        for (int i = all.length() - 3; isGrouped && i > 0; i -= 3) {
            all.insert(i, ',');
        }
        boolean isZero = !(all.toString() + rest).matches(".*[1-9].*");
        return to.append(number < 0 && !isZero ? "-" : "").append(front).append(all)
                .append(rest.length() > 0 ? "." : "").append(rest).append(back);
    }
}

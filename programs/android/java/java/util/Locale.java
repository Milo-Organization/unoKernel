package java.util;

public final class Locale implements Cloneable, java.io.Serializable {
    public static final Locale ENGLISH = new Locale("en");
    public static final Locale US = new Locale("en", "US");
    public static final Locale UK = new Locale("en", "GB");
    public static final Locale CANADA = new Locale("en", "CA");
    public static final Locale FRENCH = new Locale("fr");
    public static final Locale FRANCE = new Locale("fr", "FR");
    public static final Locale GERMAN = new Locale("de");
    public static final Locale GERMANY = new Locale("de", "DE");
    public static final Locale ITALIAN = new Locale("it");
    public static final Locale ITALY = new Locale("it", "IT");
    public static final Locale JAPANESE = new Locale("ja");
    public static final Locale JAPAN = new Locale("ja", "JP");
    public static final Locale KOREAN = new Locale("ko");
    public static final Locale KOREA = new Locale("ko", "KR");
    public static final Locale CHINESE = new Locale("zh");
    public static final Locale CHINA = new Locale("zh", "CN");
    public static final Locale ROOT = new Locale("");
    private static Locale current = US;

    public enum Category {
        DISPLAY, FORMAT
    }

    private final String language;
    private final String country;
    private final String variant;

    public Locale(String language) {
        this(language, "", "");
    }

    public Locale(String language, String country) {
        this(language, country, "");
    }

    public Locale(String language, String country, String variant) {
        this.language = language.toLowerCase();
        this.country = country.toUpperCase();
        this.variant = variant;
    }

    public static Locale getDefault() {
        return current;
    }

    public static Locale getDefault(Category category) {
        return current;
    }

    public static void setDefault(Locale locale) {
        current = Objects.requireNonNull(locale);
    }

    public static Locale forLanguageTag(String tag) {
        String[] parts = tag.split("-");
        String country = "";
        for (int i = 1; i < parts.length; i++) {
            country = parts[i].length() == 2 ? parts[i] : country;
        }
        return new Locale(parts[0].equals("und") ? "" : parts[0], country);
    }

    public static Locale[] getAvailableLocales() {
        return new Locale[] {US};
    }

    public String getLanguage() {
        return language;
    }

    public String getCountry() {
        return country;
    }

    public String getVariant() {
        return variant;
    }

    public String getScript() {
        return "";
    }

    public String getISO3Language() {
        return language;
    }

    public String getDisplayLanguage() {
        return language;
    }

    public String getDisplayCountry() {
        return country;
    }

    public String getDisplayName() {
        return toString();
    }

    public String toLanguageTag() {
        return language.isEmpty() ? "und" : country.isEmpty() ? language : language + "-" + country;
    }

    @Override
    public String toString() {
        return country.isEmpty() ? language : language + "_" + country;
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Locale && toString().equals(other.toString())
                && variant.equals(((Locale) other).variant);
    }

    @Override
    public int hashCode() {
        return toString().hashCode();
    }

    @Override
    public Object clone() {
        return this;
    }
}

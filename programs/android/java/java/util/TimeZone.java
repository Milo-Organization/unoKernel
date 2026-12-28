package java.util;

/** A shift from the time in London. The desktop only knows one, without summer time. */
public class TimeZone implements Cloneable, java.io.Serializable {
    public static final int SHORT = 0;
    public static final int LONG = 1;
    private static TimeZone current;

    private final String id;
    private final int shift;

    TimeZone(String id, int shift) {
        this.id = id;
        this.shift = shift;
    }

    /** The minutes that someone has chosen in the settings. */
    private static native int systemShift();

    public static synchronized TimeZone getDefault() {
        if (current == null) {
            int minutes = systemShift();
            int all = Math.abs(minutes);
            String digits = "" + all / 60 / 10 + all / 60 % 10 + ":" + all % 60 / 10 + all % 60 % 10;
            current = new TimeZone("GMT" + (minutes < 0 ? "-" : "+") + digits, minutes * 60000);
        }
        return current;
    }

    public static void setDefault(TimeZone zone) {
        current = zone;
    }

    public static TimeZone getTimeZone(String id) {
        if (id.startsWith("GMT") && id.length() > 4) {
            String[] parts = id.substring(4).split(":");
            int hours = Integer.parseInt(parts[0]);
            int minutes = parts.length > 1 ? Integer.parseInt(parts[1]) : 0;
            int all = (hours * 60 + minutes) * 60000;
            return new TimeZone(id, id.charAt(3) == '-' ? -all : all);
        }
        return new TimeZone(id.equals("UTC") ? "UTC" : "GMT", 0);
    }

    public static String[] getAvailableIDs() {
        return new String[] {"UTC", "GMT"};
    }

    public String getID() {
        return id;
    }

    public String getDisplayName() {
        return id;
    }

    public String getDisplayName(boolean isSummer, int style) {
        return id;
    }

    public int getRawOffset() {
        return shift;
    }

    public int getOffset(long time) {
        return shift;
    }

    public int getDSTSavings() {
        return 0;
    }

    public boolean useDaylightTime() {
        return false;
    }

    public boolean inDaylightTime(Date date) {
        return false;
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof TimeZone && ((TimeZone) other).id.equals(id);
    }

    @Override
    public int hashCode() {
        return id.hashCode();
    }

    @Override
    public Object clone() {
        return this;
    }
}

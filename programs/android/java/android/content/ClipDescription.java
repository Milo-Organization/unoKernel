package android.content;

public class ClipDescription implements android.os.Parcelable {
    public static final String MIMETYPE_TEXT_PLAIN = "text/plain";
    public static final String MIMETYPE_TEXT_HTML = "text/html";
    public static final String MIMETYPE_TEXT_URILIST = "text/uri-list";
    public static final String MIMETYPE_TEXT_INTENT = "text/vnd.android.intent";
    public static final String EXTRA_IS_SENSITIVE = "android.content.extra.IS_SENSITIVE";
    private final CharSequence label;
    private final String[] types;
    private android.os.PersistableBundle extras;

    public ClipDescription(CharSequence label, String[] types) {
        this.label = label;
        this.types = types;
    }

    public CharSequence getLabel() {
        return label;
    }

    public int getMimeTypeCount() {
        return types.length;
    }

    public String getMimeType(int index) {
        return types[index];
    }

    public boolean hasMimeType(String type) {
        for (String each : types) {
            if (compareMimeTypes(each, type)) {
                return true;
            }
        }
        return false;
    }

    public static boolean compareMimeTypes(String type, String wanted) {
        return wanted.equals("*/*") || wanted.equals(type) || wanted.endsWith("/*") && type.startsWith(
                wanted.substring(0, wanted.length() - 1));
    }

    public android.os.PersistableBundle getExtras() {
        return extras;
    }

    public void setExtras(android.os.PersistableBundle extras) {
        this.extras = extras;
    }

    @Override
    public int describeContents() {
        return 0;
    }

    @Override
    public void writeToParcel(android.os.Parcel parcel, int flags) {
        parcel.writeValue(this);
    }
}

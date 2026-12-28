package android.os;

import java.util.Locale;

public final class LocaleList implements Parcelable {
    private final Locale[] all;

    public LocaleList(Locale... all) {
        this.all = all;
    }

    public static LocaleList getDefault() {
        return new LocaleList(Locale.getDefault());
    }

    public static LocaleList getAdjustedDefault() {
        return getDefault();
    }

    public static LocaleList getEmptyLocaleList() {
        return new LocaleList();
    }

    public static LocaleList forLanguageTags(String tags) {
        String[] parts = tags.isEmpty() ? new String[0] : tags.split(",");
        Locale[] all = new Locale[parts.length];
        for (int i = 0; i < parts.length; i++) {
            all[i] = Locale.forLanguageTag(parts[i]);
        }
        return new LocaleList(all);
    }

    public static void setDefault(LocaleList list) {
        if (!list.isEmpty()) {
            Locale.setDefault(list.get(0));
        }
    }

    public Locale get(int place) {
        return place < all.length ? all[place] : null;
    }

    public int size() {
        return all.length;
    }

    public boolean isEmpty() {
        return all.length == 0;
    }

    public Locale getFirstMatch(String[] tags) {
        return isEmpty() ? null : all[0];
    }

    public String toLanguageTags() {
        StringBuilder text = new StringBuilder();
        for (Locale each : all) {
            text.append(text.length() == 0 ? "" : ",").append(each.toLanguageTag());
        }
        return text.toString();
    }

    @Override
    public int describeContents() {
        return 0;
    }

    @Override
    public void writeToParcel(Parcel parcel, int flags) {
        parcel.writeValue(this);
    }
}

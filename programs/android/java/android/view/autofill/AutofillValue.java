package android.view.autofill;

import android.os.Parcel;
import android.os.Parcelable;

public final class AutofillValue implements Parcelable {
    private final Object value;

    private AutofillValue(Object value) {
        this.value = value;
    }

    public static AutofillValue forText(CharSequence text) {
        return text == null ? null : new AutofillValue(text);
    }

    public static AutofillValue forToggle(boolean isOn) {
        return new AutofillValue(isOn);
    }

    public static AutofillValue forList(int index) {
        return new AutofillValue(index);
    }

    public static AutofillValue forDate(long time) {
        return new AutofillValue(time);
    }

    public boolean isText() {
        return value instanceof CharSequence;
    }

    public CharSequence getTextValue() {
        return (CharSequence) value;
    }

    public boolean isToggle() {
        return value instanceof Boolean;
    }

    public boolean getToggleValue() {
        return (Boolean) value;
    }

    public boolean isList() {
        return value instanceof Integer;
    }

    public int getListValue() {
        return (Integer) value;
    }

    public boolean isDate() {
        return value instanceof Long;
    }

    public long getDateValue() {
        return (Long) value;
    }

    @Override
    public int describeContents() {
        return 0;
    }

    @Override
    public void writeToParcel(Parcel parcel, int flags) {
        parcel.writeValue(value);
    }
}

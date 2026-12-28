package android.view.autofill;

import android.os.Parcel;
import android.os.Parcelable;

public final class AutofillId implements Parcelable {
    private final int id;

    public AutofillId(int id) {
        this.id = id;
    }

    public static AutofillId create(android.view.View host, int id) {
        return new AutofillId(id);
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof AutofillId && ((AutofillId) other).id == id;
    }

    @Override
    public int hashCode() {
        return id;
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

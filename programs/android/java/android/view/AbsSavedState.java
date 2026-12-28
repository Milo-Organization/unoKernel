package android.view;

import android.os.Parcel;
import android.os.Parcelable;

public abstract class AbsSavedState implements Parcelable {
    public static final AbsSavedState EMPTY_STATE = new AbsSavedState() {
    };
    public static final Parcelable.Creator<AbsSavedState> CREATOR = null;
    private final Parcelable above;

    private AbsSavedState() {
        above = null;
    }

    protected AbsSavedState(Parcelable above) {
        if (above == null) {
            throw new IllegalArgumentException("superState must not be null");
        }
        this.above = above == EMPTY_STATE ? null : above;
    }

    protected AbsSavedState(Parcel parcel) {
        this(parcel, null);
    }

    protected AbsSavedState(Parcel parcel, ClassLoader loader) {
        Parcelable read = parcel.readParcelable(loader);
        above = read == null ? EMPTY_STATE : read;
    }

    public final Parcelable getSuperState() {
        return above;
    }

    @Override
    public int describeContents() {
        return 0;
    }

    @Override
    public void writeToParcel(Parcel parcel, int flags) {
        parcel.writeParcelable(above, flags);
    }
}

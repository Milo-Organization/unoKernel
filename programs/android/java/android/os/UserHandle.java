package android.os;

public final class UserHandle implements Parcelable {
    @Override
    public boolean equals(Object other) {
        return other instanceof UserHandle;
    }

    @Override
    public int hashCode() {
        return 0;
    }

    @Override
    public int describeContents() {
        return 0;
    }

    @Override
    public void writeToParcel(Parcel parcel, int flags) {
    }
}

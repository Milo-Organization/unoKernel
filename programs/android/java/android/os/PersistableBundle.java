package android.os;

public final class PersistableBundle extends BaseBundle implements Cloneable, Parcelable {
    public PersistableBundle() {
    }

    public PersistableBundle(int room) {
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

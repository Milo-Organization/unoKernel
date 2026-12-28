package android.os;

public interface Parcelable {
    int PARCELABLE_WRITE_RETURN_VALUE = 1;

    interface Creator<T> {
        T createFromParcel(Parcel parcel);

        T[] newArray(int size);
    }

    interface ClassLoaderCreator<T> extends Creator<T> {
        T createFromParcel(Parcel parcel, ClassLoader loader);
    }

    int describeContents();

    void writeToParcel(Parcel parcel, int flags);
}

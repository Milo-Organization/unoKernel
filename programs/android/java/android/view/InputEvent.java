package android.view;

public abstract class InputEvent implements android.os.Parcelable {
    int source;
    long time;

    public final InputDevice getDevice() {
        return InputDevice.getDevice(getDeviceId());
    }

    public int getDeviceId() {
        return (source & InputDevice.SOURCE_KEYBOARD) == InputDevice.SOURCE_KEYBOARD ? 1 : 2;
    }

    public int getSource() {
        return source;
    }

    public void setSource(int source) {
        this.source = source;
    }

    public boolean isFromSource(int source) {
        return (this.source & source) == source;
    }

    public long getEventTime() {
        return time;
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

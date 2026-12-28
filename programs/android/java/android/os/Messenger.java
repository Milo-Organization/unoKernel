package android.os;

public final class Messenger implements Parcelable {
    private final Handler target;

    public Messenger(Handler target) {
        this.target = target;
    }

    public Messenger(IBinder binder) {
        target = binder instanceof Way ? ((Way) binder).target : null;
    }

    private static final class Way extends Binder {
        final Handler target;

        Way(Handler target) {
            this.target = target;
        }
    }

    public void send(Message message) throws RemoteException {
        if (target == null) {
            throw new DeadObjectException();
        }
        target.sendMessage(message);
    }

    public IBinder getBinder() {
        return new Way(target);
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

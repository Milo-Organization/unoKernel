package android.os;

public class Binder implements IBinder {
    private IInterface owner;
    private String name;

    public Binder() {
    }

    public Binder(String name) {
        this.name = name;
    }

    public static int getCallingUid() {
        return Process.myUid();
    }

    public static int getCallingPid() {
        return Process.myPid();
    }

    public static long clearCallingIdentity() {
        return 0;
    }

    public static void restoreCallingIdentity(long token) {
    }

    public void attachInterface(IInterface owner, String name) {
        this.owner = owner;
        this.name = name;
    }

    @Override
    public String getInterfaceDescriptor() {
        return name;
    }

    @Override
    public boolean pingBinder() {
        return true;
    }

    @Override
    public boolean isBinderAlive() {
        return true;
    }

    @Override
    public IInterface queryLocalInterface(String name) {
        return name.equals(this.name) ? owner : null;
    }

    protected boolean onTransact(int code, Parcel data, Parcel reply, int flags) throws RemoteException {
        return false;
    }

    @Override
    public final boolean transact(int code, Parcel data, Parcel reply, int flags) throws RemoteException {
        data.setDataPosition(0);
        boolean result = onTransact(code, data, reply, flags);
        if (reply != null) {
            reply.setDataPosition(0);
        }
        return result;
    }

    @Override
    public void linkToDeath(DeathRecipient recipient, int flags) {
    }

    @Override
    public boolean unlinkToDeath(DeathRecipient recipient, int flags) {
        return true;
    }
}

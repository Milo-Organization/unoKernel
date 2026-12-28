package android.os;

public final class Message implements Parcelable {
    public int what;
    public int arg1;
    public int arg2;
    public Object obj;
    public Messenger replyTo;
    long when;
    Bundle data;
    Handler target;
    Runnable callback;
    Message next;
    boolean isAsynchronous;

    public static Message obtain() {
        return new Message();
    }

    public static Message obtain(Message other) {
        Message message = new Message();
        message.copyFrom(other);
        return message;
    }

    public static Message obtain(Handler target) {
        return obtain(target, 0);
    }

    public static Message obtain(Handler target, Runnable callback) {
        Message message = obtain(target, 0);
        message.callback = callback;
        return message;
    }

    public static Message obtain(Handler target, int what) {
        return obtain(target, what, 0, 0, null);
    }

    public static Message obtain(Handler target, int what, Object object) {
        return obtain(target, what, 0, 0, object);
    }

    public static Message obtain(Handler target, int what, int arg1, int arg2) {
        return obtain(target, what, arg1, arg2, null);
    }

    public static Message obtain(Handler target, int what, int arg1, int arg2, Object object) {
        Message message = new Message();
        message.target = target;
        message.what = what;
        message.arg1 = arg1;
        message.arg2 = arg2;
        message.obj = object;
        return message;
    }

    public void copyFrom(Message other) {
        what = other.what;
        arg1 = other.arg1;
        arg2 = other.arg2;
        obj = other.obj;
        replyTo = other.replyTo;
        data = other.data;
        target = other.target;
        callback = other.callback;
    }

    public void recycle() {
    }

    public long getWhen() {
        return when;
    }

    public Handler getTarget() {
        return target;
    }

    public void setTarget(Handler target) {
        this.target = target;
    }

    public Runnable getCallback() {
        return callback;
    }

    public Bundle getData() {
        if (data == null) {
            data = new Bundle();
        }
        return data;
    }

    public Bundle peekData() {
        return data;
    }

    public void setData(Bundle data) {
        this.data = data;
    }

    public void sendToTarget() {
        target.sendMessage(this);
    }

    public boolean isAsynchronous() {
        return isAsynchronous;
    }

    public void setAsynchronous(boolean isAsynchronous) {
        this.isAsynchronous = isAsynchronous;
    }

    @Override
    public int describeContents() {
        return 0;
    }

    @Override
    public void writeToParcel(Parcel parcel, int flags) {
        parcel.writeValue(this);
    }

    @Override
    public String toString() {
        return "{ when=" + when + " what=" + what + " target=" + target + " }";
    }
}

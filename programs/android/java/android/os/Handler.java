package android.os;

public class Handler {
    public interface Callback {
        boolean handleMessage(Message message);
    }

    private final Looper looper;
    private final Callback callback;

    public Handler() {
        this(Looper.myLooper(), null);
    }

    public Handler(Callback callback) {
        this(Looper.myLooper(), callback);
    }

    public Handler(Looper looper) {
        this(looper, null);
    }

    public Handler(Looper looper, Callback callback) {
        if (looper == null) {
            throw new RuntimeException("Can't create handler inside thread " + Thread.currentThread()
                    + " that has not called Looper.prepare()");
        }
        this.looper = looper;
        this.callback = callback;
    }

    public static Handler createAsync(Looper looper) {
        return new Handler(looper);
    }

    public static Handler createAsync(Looper looper, Callback callback) {
        return new Handler(looper, callback);
    }

    public void handleMessage(Message message) {
    }

    public void dispatchMessage(Message message) {
        if (message.callback != null) {
            message.callback.run();
        } else if (callback == null || !callback.handleMessage(message)) {
            handleMessage(message);
        }
    }

    public final Looper getLooper() {
        return looper;
    }

    public String getMessageName(Message message) {
        return message.callback != null ? message.callback.getClass().getName() : "0x" + Integer.toHexString(
                message.what);
    }

    public final Message obtainMessage() {
        return Message.obtain(this);
    }

    public final Message obtainMessage(int what) {
        return Message.obtain(this, what);
    }

    public final Message obtainMessage(int what, Object object) {
        return Message.obtain(this, what, object);
    }

    public final Message obtainMessage(int what, int arg1, int arg2) {
        return Message.obtain(this, what, arg1, arg2);
    }

    public final Message obtainMessage(int what, int arg1, int arg2, Object object) {
        return Message.obtain(this, what, arg1, arg2, object);
    }

    public boolean sendMessageAtTime(Message message, long when) {
        message.target = this;
        return looper.queue.add(message, when);
    }

    public final boolean sendMessageAtFrontOfQueue(Message message) {
        return sendMessageAtTime(message, 0);
    }

    public final boolean sendMessageDelayed(Message message, long delay) {
        return sendMessageAtTime(message, SystemClock.uptimeMillis() + Math.max(0, delay));
    }

    public final boolean sendMessage(Message message) {
        return sendMessageDelayed(message, 0);
    }

    public final boolean sendEmptyMessage(int what) {
        return sendMessage(obtainMessage(what));
    }

    public final boolean sendEmptyMessageDelayed(int what, long delay) {
        return sendMessageDelayed(obtainMessage(what), delay);
    }

    public final boolean sendEmptyMessageAtTime(int what, long when) {
        return sendMessageAtTime(obtainMessage(what), when);
    }

    public final boolean post(Runnable action) {
        return postDelayed(action, 0);
    }

    public final boolean postDelayed(Runnable action, long delay) {
        return sendMessageDelayed(Message.obtain(this, action), delay);
    }

    public final boolean postDelayed(Runnable action, Object token, long delay) {
        Message message = Message.obtain(this, action);
        message.obj = token;
        return sendMessageDelayed(message, delay);
    }

    public final boolean postAtTime(Runnable action, long when) {
        return sendMessageAtTime(Message.obtain(this, action), when);
    }

    public final boolean postAtTime(Runnable action, Object token, long when) {
        Message message = Message.obtain(this, action);
        message.obj = token;
        return sendMessageAtTime(message, when);
    }

    public final boolean postAtFrontOfQueue(Runnable action) {
        return sendMessageAtFrontOfQueue(Message.obtain(this, action));
    }

    public final void removeCallbacks(Runnable action) {
        removeCallbacks(action, null);
    }

    public final void removeCallbacks(Runnable action, Object token) {
        if (action != null) {
            looper.queue.remove(this, action, 0, token, false, false);
        }
    }

    public final void removeMessages(int what) {
        removeMessages(what, null);
    }

    public final void removeMessages(int what, Object object) {
        looper.queue.remove(this, null, what, object, false, false);
    }

    public final void removeCallbacksAndMessages(Object token) {
        looper.queue.remove(this, null, 0, token, true, false);
    }

    public final boolean hasMessages(int what) {
        return hasMessages(what, null);
    }

    public final boolean hasMessages(int what, Object object) {
        return looper.queue.remove(this, null, what, object, false, true);
    }

    public final boolean hasCallbacks(Runnable action) {
        return looper.queue.remove(this, action, 0, null, false, true);
    }

    @Override
    public String toString() {
        return "Handler (" + getClass().getName() + ") {" + Integer.toHexString(System.identityHashCode(this)) + "}";
    }
}

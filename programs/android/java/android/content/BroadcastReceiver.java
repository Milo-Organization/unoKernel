package android.content;

public abstract class BroadcastReceiver {
    public static class PendingResult {
        public final void finish() {
        }
    }

    private int code;
    private String data;
    private android.os.Bundle extras;
    private boolean isAborted;

    public abstract void onReceive(Context context, Intent intent);

    public final PendingResult goAsync() {
        return new PendingResult();
    }

    public final int getResultCode() {
        return code;
    }

    public final void setResultCode(int code) {
        this.code = code;
    }

    public final String getResultData() {
        return data;
    }

    public final void setResultData(String data) {
        this.data = data;
    }

    public final android.os.Bundle getResultExtras(boolean makes) {
        if (extras == null && makes) {
            extras = new android.os.Bundle();
        }
        return extras;
    }

    public final void setResult(int code, String data, android.os.Bundle extras) {
        this.code = code;
        this.data = data;
        this.extras = extras;
    }

    public final void abortBroadcast() {
        isAborted = true;
    }

    public final boolean getAbortBroadcast() {
        return isAborted;
    }

    public final boolean isOrderedBroadcast() {
        return false;
    }

    public final boolean isInitialStickyBroadcast() {
        return false;
    }

    public android.os.IBinder peekService(Context context, Intent service) {
        return null;
    }
}

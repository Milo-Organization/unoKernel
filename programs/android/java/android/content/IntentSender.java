package android.content;

public class IntentSender implements android.os.Parcelable {
    public static class SendIntentException extends android.util.AndroidException {
        public SendIntentException() {
        }

        public SendIntentException(String message) {
            super(message);
        }
    }

    private final android.app.PendingIntent target;

    public IntentSender(android.app.PendingIntent target) {
        this.target = target;
    }

    /** Hears when it was sent. */
    public interface OnFinished {
        void onSendFinished(IntentSender sender, Intent intent, int code, String text, android.os.Bundle extras);
    }

    public void sendIntent(Context context, int code, Intent more, OnFinished listener, android.os.Handler handler)
            throws SendIntentException {
        try {
            target.send(context, code, more);
        } catch (android.app.PendingIntent.CanceledException error) {
            throw new SendIntentException(error.getMessage());
        }
        if (listener != null) {
            Runnable tell = () -> listener.onSendFinished(this, more, code, null, null);
            if (handler == null) {
                tell.run();
            } else {
                handler.post(tell);
            }
        }
    }

    public String getCreatorPackage() {
        return target.getCreatorPackage();
    }

    /** What gets sent. */
    public android.app.PendingIntent target() {
        return target;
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

package android.app;

import android.content.Context;
import android.content.Intent;
import android.content.IntentSender;
import android.os.Bundle;
import android.os.Handler;
import android.os.Parcel;
import android.os.Parcelable;
import android.util.AndroidException;

/** An intent that is sent later, maybe by someone else. */
public final class PendingIntent implements Parcelable {
    public static final int FLAG_ALLOW_UNSAFE_IMPLICIT_INTENT = 16777216;
    public static final int FLAG_CANCEL_CURRENT = 268435456;
    public static final int FLAG_IMMUTABLE = 67108864;
    public static final int FLAG_MUTABLE = 33554432;
    public static final int FLAG_NO_CREATE = 536870912;
    public static final int FLAG_ONE_SHOT = 1073741824;
    public static final int FLAG_UPDATE_CURRENT = 134217728;
    private static final int ACTIVITY = 0;
    private static final int BROADCAST = 1;
    private static final int SERVICE = 2;
    private static final java.util.List<PendingIntent> ALL = new java.util.ArrayList<>();

    public static class CanceledException extends AndroidException {
        public CanceledException() {
        }

        public CanceledException(String name) {
            super(name);
        }

        public CanceledException(Exception cause) {
            super(cause);
        }
    }

    public interface OnFinished {
        void onSendFinished(PendingIntent pending, Intent intent, int code, String data, Bundle extras);
    }

    private final Context context;
    private final int kind;
    private final int code;
    private final boolean isOnce;
    private Intent[] intents;
    private boolean isCancelled;

    private PendingIntent(Context context, int kind, int code, Intent[] intents, int flags) {
        this.context = context.getApplicationContext();
        this.kind = kind;
        this.code = code;
        this.intents = intents;
        isOnce = (flags & FLAG_ONE_SHOT) != 0;
    }

    private static PendingIntent get(Context context, int kind, int code, Intent[] wanted, int flags) {
        Intent[] intents = new Intent[wanted.length];
        for (int i = 0; i < intents.length; i++) {
            intents[i] = new Intent(wanted[i]);
        }
        synchronized (ALL) {
            for (PendingIntent each : ALL) {
                if (each.kind != kind || each.code != code || !each.intents[each.intents.length - 1].filterEquals(
                        intents[intents.length - 1])) {
                    continue;
                }
                if ((flags & FLAG_CANCEL_CURRENT) != 0) {
                    each.isCancelled = true;
                    ALL.remove(each);
                    break;
                }
                if ((flags & FLAG_UPDATE_CURRENT) != 0) {
                    each.intents = intents;
                }
                return each;
            }
            if ((flags & FLAG_NO_CREATE) != 0) {
                return null;
            }
            PendingIntent result = new PendingIntent(context, kind, code, intents, flags);
            ALL.add(result);
            return result;
        }
    }

    public static PendingIntent getActivity(Context context, int code, Intent intent, int flags) {
        return get(context, ACTIVITY, code, new Intent[] {intent}, flags);
    }

    public static PendingIntent getActivity(Context context, int code, Intent intent, int flags, Bundle options) {
        return getActivity(context, code, intent, flags);
    }

    public static PendingIntent getActivities(Context context, int code, Intent[] intents, int flags) {
        return get(context, ACTIVITY, code, intents, flags);
    }

    public static PendingIntent getActivities(Context context, int code, Intent[] intents, int flags,
            Bundle options) {
        return getActivities(context, code, intents, flags);
    }

    public static PendingIntent getBroadcast(Context context, int code, Intent intent, int flags) {
        return get(context, BROADCAST, code, new Intent[] {intent}, flags);
    }

    public static PendingIntent getService(Context context, int code, Intent intent, int flags) {
        return get(context, SERVICE, code, new Intent[] {intent}, flags);
    }

    public static PendingIntent getForegroundService(Context context, int code, Intent intent, int flags) {
        return getService(context, code, intent, flags);
    }

    public IntentSender getIntentSender() {
        return new IntentSender(this);
    }

    public void cancel() {
        isCancelled = true;
        synchronized (ALL) {
            ALL.remove(this);
        }
    }

    public void send() throws CanceledException {
        send(null, 0, null, null, null);
    }

    public void send(int code) throws CanceledException {
        send(null, code, null, null, null);
    }

    public void send(Context context, int code, Intent fill) throws CanceledException {
        send(context, code, fill, null, null);
    }

    public void send(int code, OnFinished listener, Handler handler) throws CanceledException {
        send(null, code, null, listener, handler);
    }

    public void send(Context from, int code, Intent fill, OnFinished listener, Handler handler)
            throws CanceledException {
        if (isCancelled) {
            throw new CanceledException();
        }
        for (Intent each : intents) {
            Intent intent = new Intent(each);
            if (fill != null) {
                intent.fillIn(fill, 0);
            }
            if (kind == ACTIVITY) {
                context.startActivity(intent);
            } else if (kind == BROADCAST) {
                context.sendBroadcast(intent);
            } else {
                context.startService(intent);
            }
        }
        if (isOnce) {
            cancel();
        }
        if (listener != null) {
            Intent last = intents[intents.length - 1];
            (handler == null ? new Handler(context.getMainLooper()) : handler).post(() -> listener.onSendFinished(this,
                    last, code, null, null));
        }
    }

    public String getCreatorPackage() {
        return context.getPackageName();
    }

    public String getTargetPackage() {
        return context.getPackageName();
    }

    public int getCreatorUid() {
        return android.os.Process.myUid();
    }

    public boolean isActivity() {
        return kind == ACTIVITY;
    }

    public boolean isBroadcast() {
        return kind == BROADCAST;
    }

    public boolean isService() {
        return kind == SERVICE;
    }

    public boolean isImmutable() {
        return true;
    }

    @Override
    public int describeContents() {
        return 0;
    }

    @Override
    public void writeToParcel(Parcel parcel, int flags) {
        parcel.writeValue(this);
    }

    public static void writePendingIntentOrNullToParcel(PendingIntent pending, Parcel parcel) {
        parcel.writeValue(pending);
    }

    public static PendingIntent readPendingIntentOrNullFromParcel(Parcel parcel) {
        return (PendingIntent) parcel.readValue(null);
    }
}


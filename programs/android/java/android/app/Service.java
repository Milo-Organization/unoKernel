package android.app;

import android.content.ComponentCallbacks2;
import android.content.Context;
import android.content.ContextWrapper;
import android.content.Intent;
import android.content.res.Configuration;
import android.os.IBinder;

public abstract class Service extends ContextWrapper implements ComponentCallbacks2 {
    public static final int START_CONTINUATION_MASK = 15;
    public static final int START_FLAG_REDELIVERY = 1;
    public static final int START_FLAG_RETRY = 2;
    public static final int START_NOT_STICKY = 2;
    public static final int START_REDELIVER_INTENT = 3;
    public static final int START_STICKY = 1;
    public static final int START_STICKY_COMPATIBILITY = 0;
    public static final int STOP_FOREGROUND_DETACH = 2;
    public static final int STOP_FOREGROUND_LEGACY = 0;
    public static final int STOP_FOREGROUND_REMOVE = 1;

    /** Ends a service. The number says which start it belongs to, or is below 0 for all. */
    public interface Ender {
        void end(Service service, int count);
    }

    private Application application;
    private Ender ender;

    public Service() {
        super(null);
    }

    public final void attach(Context context, Application application, Ender ender) {
        this.application = application;
        this.ender = ender;
        attachBaseContext(context);
    }

    public final Application getApplication() {
        return application;
    }

    public void onCreate() {
    }

    public void onStart(Intent intent, int count) {
    }

    public int onStartCommand(Intent intent, int flags, int count) {
        onStart(intent, count);
        return START_STICKY;
    }

    public void onDestroy() {
    }

    public abstract IBinder onBind(Intent intent);

    public boolean onUnbind(Intent intent) {
        return false;
    }

    public void onRebind(Intent intent) {
    }

    public void onTaskRemoved(Intent intent) {
    }

    @Override
    public void onConfigurationChanged(Configuration configuration) {
    }

    @Override
    public void onLowMemory() {
    }

    @Override
    public void onTrimMemory(int level) {
    }

    public final void stopSelf() {
        ender.end(this, -1);
    }

    public final void stopSelf(int count) {
        ender.end(this, count);
    }

    public final boolean stopSelfResult(int count) {
        ender.end(this, count);
        return true;
    }

    public final void startForeground(int id, Notification notification) {
    }

    public final void startForeground(int id, Notification notification, int type) {
    }

    public final void stopForeground(boolean removes) {
    }

    public final void stopForeground(int flags) {
    }
}

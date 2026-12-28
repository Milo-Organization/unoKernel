package android.app;

import android.content.Intent;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.IBinder;

public abstract class IntentService extends Service {
    private final String name;
    private HandlerThread thread;
    private Handler handler;

    public IntentService(String name) {
        this.name = name;
    }

    public void setIntentRedelivery(boolean isOn) {
    }

    @Override
    public void onCreate() {
        super.onCreate();
        thread = new HandlerThread("IntentService[" + name + "]");
        thread.start();
        handler = new Handler(thread.getLooper());
    }

    @Override
    public void onStart(Intent intent, int count) {
        handler.post(() -> {
            onHandleIntent(intent);
            stopSelf(count);
        });
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int count) {
        onStart(intent, count);
        return START_NOT_STICKY;
    }

    @Override
    public void onDestroy() {
        thread.quit();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    protected abstract void onHandleIntent(Intent intent);
}

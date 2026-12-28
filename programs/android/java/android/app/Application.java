package android.app;

import android.content.ComponentCallbacks;
import android.content.ComponentCallbacks2;
import android.content.Context;
import android.content.ContextWrapper;
import android.content.res.Configuration;
import android.os.Bundle;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;

public class Application extends ContextWrapper implements ComponentCallbacks2 {
    public interface ActivityLifecycleCallbacks {
        default void onActivityPreCreated(Activity activity, Bundle state) {
        }

        void onActivityCreated(Activity activity, Bundle state);

        default void onActivityPostCreated(Activity activity, Bundle state) {
        }

        default void onActivityPreStarted(Activity activity) {
        }

        void onActivityStarted(Activity activity);

        default void onActivityPostStarted(Activity activity) {
        }

        default void onActivityPreResumed(Activity activity) {
        }

        void onActivityResumed(Activity activity);

        default void onActivityPostResumed(Activity activity) {
        }

        default void onActivityPrePaused(Activity activity) {
        }

        void onActivityPaused(Activity activity);

        default void onActivityPostPaused(Activity activity) {
        }

        default void onActivityPreStopped(Activity activity) {
        }

        void onActivityStopped(Activity activity);

        default void onActivityPostStopped(Activity activity) {
        }

        default void onActivityPreSaveInstanceState(Activity activity, Bundle state) {
        }

        void onActivitySaveInstanceState(Activity activity, Bundle state);

        default void onActivityPostSaveInstanceState(Activity activity, Bundle state) {
        }

        default void onActivityPreDestroyed(Activity activity) {
        }

        void onActivityDestroyed(Activity activity);

        default void onActivityPostDestroyed(Activity activity) {
        }
    }

    public interface OnProvideAssistDataListener {
        void onProvideAssistData(Activity activity, Bundle data);
    }

    private final List<ActivityLifecycleCallbacks> callbacks = new ArrayList<>();
    private final List<ComponentCallbacks> components = new ArrayList<>();

    public Application() {
        super(null);
    }

    /** Gives it its surroundings before anything else happens. */
    public final void attach(Context context) {
        attachBaseContext(context);
    }

    public static String getProcessName() {
        return uno.App.get().manifest().app.packageName;
    }

    public void onCreate() {
    }

    public void onTerminate() {
    }

    @Override
    public void onConfigurationChanged(Configuration configuration) {
        for (ComponentCallbacks each : new ArrayList<>(components)) {
            each.onConfigurationChanged(configuration);
        }
    }

    @Override
    public void onLowMemory() {
    }

    @Override
    public void onTrimMemory(int level) {
    }

    @Override
    public void registerComponentCallbacks(ComponentCallbacks callback) {
        components.add(callback);
    }

    @Override
    public void unregisterComponentCallbacks(ComponentCallbacks callback) {
        components.remove(callback);
    }

    public void registerActivityLifecycleCallbacks(ActivityLifecycleCallbacks callback) {
        callbacks.add(callback);
    }

    public void unregisterActivityLifecycleCallbacks(ActivityLifecycleCallbacks callback) {
        callbacks.remove(callback);
    }

    void tell(Consumer<ActivityLifecycleCallbacks> what) {
        for (ActivityLifecycleCallbacks callback : new ArrayList<>(callbacks)) {
            what.accept(callback);
        }
    }
}

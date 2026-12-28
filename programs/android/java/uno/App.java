package uno;

import android.app.Activity;
import android.app.Application;
import android.content.ActivityNotFoundException;
import android.content.BroadcastReceiver;
import android.content.ComponentCallbacks;
import android.content.ContentProvider;
import android.content.ContentResolver;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.content.pm.ProviderInfo;
import android.content.res.AssetManager;
import android.content.res.Configuration;
import android.content.res.Resources;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import java.util.ArrayList;
import java.util.List;
import org.xmlpull.v1.XmlPullParserException;

/** Runs the parts of an app: its screens, services and everything that waits for messages. */
public final class App {
    private static App one;

    /** One screen of the app that is open. */
    private static final class Entry {
        final Activity activity;
        final Entry caller;
        final int code;
        final Manifest.Part part;
        int state;
        Bundle saved;

        Entry(Activity activity, Entry caller, int code, Manifest.Part part) {
            this.activity = activity;
            this.caller = caller;
            this.code = code;
            this.part = part;
        }
    }

    private static final class Receiver {
        final BroadcastReceiver receiver;
        final IntentFilter filter;
        final Handler handler;

        Receiver(BroadcastReceiver receiver, IntentFilter filter, Handler handler) {
            this.receiver = receiver;
            this.filter = filter;
            this.handler = handler;
        }
    }

    private static final int CREATED = 1;
    private static final int STARTED = 2;
    private static final int RESUMED = 3;
    private static final int DESTROYED = 4;

    private final Manifest manifest;
    private final AppContext context;
    private final PackageManager packages;
    private final ContentResolver resolver;
    private final Permissions permissions = new Permissions(this);
    private final Services services = new Services(this);
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final List<ComponentCallbacks> listeners = new ArrayList<>();
    private final List<Receiver> receivers = new ArrayList<>();
    private final List<Entry> entries = new ArrayList<>();
    private Application application;

    private App(String path, String folder, int number) throws XmlPullParserException {
        manifest = new Manifest(number);
        String name = manifest.app.packageName;
        if (number == 1 && !Shelf.isName(name)) {
            throw new XmlPullParserException("The name of the package makes no sense: " + name);
        }
        manifest.app.applicationInfo.sourceDir = path;
        manifest.app.applicationInfo.publicSourceDir = path;
        manifest.app.applicationInfo.dataDir = folder + "/" + manifest.app.packageName;
        if (number == 1) {
            Shelf.confine(manifest.app.applicationInfo.dataDir, path);
        }
        Resources system = Resources.getSystem();
        context = new AppContext(this, new Resources(new AssetManager(), system.getDisplayMetrics(), system
                .getConfiguration()));
        packages = new PackageManager(context, manifest);
        resolver = new ContentResolver(context);
    }

    /** Shows a message for a moment. */
    public static void say(String text) {
        android.widget.Toast.makeText(one.context, text, android.widget.Toast.LENGTH_LONG).show();
    }

    public static App get() {
        return one;
    }

    public Manifest manifest() {
        return manifest;
    }

    public AppContext context() {
        return context;
    }

    public Application application() {
        return application;
    }

    public Permissions permissions() {
        return permissions;
    }

    Services services() {
        return services;
    }

    Handler handler() {
        return handler;
    }

    PackageManager packages() {
        return packages;
    }

    ContentResolver resolver() {
        return resolver;
    }

    List<ComponentCallbacks> listeners() {
        return listeners;
    }

    /** The best part of the app for an intent, if it has one. */
    Manifest.Part part(List<Manifest.Part> all, Intent intent) {
        List<Manifest.Part> found = manifest.find(all, intent, manifest.app.packageName);
        return found.isEmpty() ? null : found.get(0);
    }

    /** Makes an object of a class that the manifest names. */
    static Object make(String name) {
        try {
            java.lang.reflect.Constructor<?> constructor = Class.forName(name).getDeclaredConstructor();
            constructor.setAccessible(true);
            return constructor.newInstance();
        } catch (java.lang.reflect.InvocationTargetException error) {
            throw new RuntimeException("Unable to start " + name, error.getCause());
        } catch (ReflectiveOperationException error) {
            throw new RuntimeException("Unable to instantiate " + name + ": " + error, error);
        }
    }

    /**
     * Opens the app. The arguments are the path of its file and the folder for apps. A third one says that
     * the app should not run. The manager offers to install it instead, if there is one.
     */
    public static void main(String[] arguments) throws Exception {
        Looper.prepareMainLooper();
        boolean isManager = arguments.length > 2;
        if (isManager) {
            Manager.folder = arguments[1];
            Manager.hasNew = !arguments[0].isEmpty();
        }
        App app = new App(arguments[0], arguments[1], isManager ? 0 : 1);
        one = app;
        Manifest.Part first = app.manifest.first();
        if (first == null) {
            throw new ActivityNotFoundException("The app has no screen to start with.");
        }
        CharSequence title = app.packages.getApplicationLabel(app.manifest.app.applicationInfo);
        int turned = ((ActivityInfo) first.info).screenOrientation;
        boolean isWide = turned == ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE || turned
                == ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE || turned
                == ActivityInfo.SCREEN_ORIENTATION_USER_LANDSCAPE;
        if (!Stage.get().open(title.toString(), isWide)) {
            throw new IllegalStateException("There is no desktop for a window.");
        }
        Intent intent = new Intent(Intent.ACTION_MAIN);
        intent.addCategory(Intent.CATEGORY_LAUNCHER);
        intent.setClassName(app.manifest.app.packageName, first.info.name);
        Thread.setDefaultUncaughtExceptionHandler((thread, error) -> app.handler.postAtFrontOfQueue(() -> app.fail(
                error)));
        try {
            if (isManager || Shelf.claim(app.manifest.app.packageName)) {
                app.begin();
                app.start(null, intent, -1);
            } else {
                app.end("is open already", "Two of the same app would get in the way of each other.");
            }
            Looper.loop();
        } catch (Throwable error) {
            app.fail(error);
            Looper.loop();
        }
    }

    /** Ends the app after an error in it, once the user knows. */
    private void fail(Throwable error) {
        error.printStackTrace();
        entries.clear();
        Stage.get().clear();
        String reason = error instanceof NoClassDefFoundError || error instanceof NoSuchMethodError
                || error instanceof NoSuchFieldError ? "It needs a part of Android that is not there yet:\n" + error
                .getMessage() : error.toString();
        end("has stopped", reason);
    }

    /** Tells the user why there is nothing to see, and ends the program after that. */
    private void end(String what, String reason) {
        new android.app.AlertDialog.Builder(context, uno.R.style.Look_Follow_Alert)
                .setTitle(packages.getApplicationLabel(manifest.app.applicationInfo) + " " + what)
                .setMessage(reason).setPositiveButton("Close", null).setOnDismissListener(dialog -> System.exit(1))
                .show();
    }

    private void begin() {
        String name = manifest.app.applicationInfo.className;
        application = (Application) make(name == null ? Application.class.getName() : name);
        application.attach(context);
        for (Manifest.Part part : manifest.providers) {
            ContentProvider provider = (ContentProvider) make(part.info.name);
            provider.attachInfo(application, (ProviderInfo) part.info);
            resolver.add(((ProviderInfo) part.info).authority, provider);
        }
        application.onCreate();
    }

    // ---- Screens ----

    private Entry entry(Activity activity) {
        for (Entry each : entries) {
            if (each.activity == activity) {
                return each;
            }
        }
        return null;
    }

    private Entry top() {
        return entries.isEmpty() ? null : entries.get(entries.size() - 1);
    }

    public boolean isLowest(Activity activity) {
        return !entries.isEmpty() && entries.get(0).activity == activity;
    }

    /** Opens another screen. The code is below 0 if nobody waits for a result. */
    public void start(Activity caller, Intent wanted, int code) {
        Intent intent = new Intent(wanted);
        Manifest.Part part = part(manifest.activities, intent);
        if (part == null) {
            if (Outside.open(caller == null ? context : caller, intent)) {
                if (code >= 0) {
                    handler.post(() -> caller.performResult(code, Activity.RESULT_CANCELED, null));
                }
                return;
            }
            throw new ActivityNotFoundException("No Activity found to handle " + intent);
        }
        ActivityInfo info = (ActivityInfo) part.info;
        Entry from = caller == null ? null : entry(caller);
        handler.post(() -> {
            if (!reuse(info, intent, code)) {
                launch(part, intent, from, code, null, -1);
            }
        });
    }

    /** Whether an open screen takes the intent. */
    private boolean reuse(ActivityInfo info, Intent intent, int code) {
        int flags = intent.getFlags();
        Entry top = top();
        boolean isSingle = info.launchMode == ActivityInfo.LAUNCH_SINGLE_TASK || info.launchMode
                == ActivityInfo.LAUNCH_SINGLE_INSTANCE;
        if ((flags & Intent.FLAG_ACTIVITY_CLEAR_TASK) != 0) {
            for (Entry each : new ArrayList<>(entries)) {
                each.activity.finish();
            }
            return false;
        }
        boolean isTop = top != null && top.part.info.name.equals(info.name) && !top.activity.isFinishing();
        if (isTop && (isSingle || info.launchMode == ActivityInfo.LAUNCH_SINGLE_TOP || (flags
                & Intent.FLAG_ACTIVITY_SINGLE_TOP) != 0)) {
            again(top, intent);
            return true;
        }
        if (isSingle || (flags & Intent.FLAG_ACTIVITY_CLEAR_TOP) != 0) {
            for (int i = entries.size() - 1; i >= 0; i--) {
                Entry each = entries.get(i);
                if (!each.part.info.name.equals(info.name) || each.activity.isFinishing()) {
                    continue;
                }
                boolean stays = isSingle || (flags & Intent.FLAG_ACTIVITY_SINGLE_TOP) != 0;
                for (Entry above : new ArrayList<>(entries.subList(stays ? i + 1 : i, entries.size()))) {
                    above.activity.finish();
                }
                if (stays) {
                    again(each, intent);
                }
                return stays;
            }
        }
        if ((flags & Intent.FLAG_ACTIVITY_REORDER_TO_FRONT) != 0) {
            for (Entry each : new ArrayList<>(entries)) {
                if (each.part.info.name.equals(info.name)) {
                    entries.remove(each);
                    entries.add(each);
                    again(each, intent);
                    settle();
                    return true;
                }
            }
        }
        return false;
    }

    private void again(Entry entry, Intent intent) {
        boolean wasResumed = entry.state == RESUMED;
        if (wasResumed) {
            pause(entry);
        }
        entry.activity.performNewIntent(intent);
        settle();
    }

    private void launch(Manifest.Part part, Intent intent, Entry caller, int code, Bundle saved, int place) {
        ActivityInfo info = (ActivityInfo) part.info;
        Entry before = top();
        if (before != null && before.state == RESUMED && place < 0) {
            pause(before);
        }
        Activity activity = (Activity) make(part.target != null ? part.target : info.name);
        Entry entry = new Entry(activity, caller, code, part);
        if (place < 0) {
            entries.add(entry);
        } else {
            entries.add(place, entry);
        }
        activity.attach(new AppContext(this, context.getResources()), application, intent, info);
        int theme = info.getThemeResource();
        activity.setTheme(theme != 0 ? theme : android.R.style.Theme_DeviceDefault_Light_DarkActionBar);
        entry.state = CREATED;
        activity.performCreate(saved);
        entry.saved = saved;
        settle();
    }

    /** Brings all screens to where they should be: the highest one runs, hidden ones rest. */
    private void settle() {
        Entry top = null;
        for (int i = entries.size() - 1; i >= 0 && top == null; i--) {
            top = entries.get(i).activity.isFinishing() ? null : entries.get(i);
        }
        if (top == null) {
            return;
        }
        if (top.state < STARTED) {
            start(top);
        }
        if (top.activity.isFinishing()) {
            return;
        }
        if (top.state == STARTED) {
            top.state = RESUMED;
            top.activity.performResume();
        }
        // Those below are only seen through a screen with holes.
        boolean isHidden = !top.activity.isTranslucent();
        for (int i = entries.indexOf(top) - 1; i >= 0; i--) {
            Entry each = entries.get(i);
            if (each.state == RESUMED) {
                pause(each);
            }
            if (isHidden && each.state == STARTED) {
                stop(each);
            } else if (!isHidden && each.state == CREATED) {
                start(each);
            }
            isHidden |= !each.activity.isTranslucent();
        }
    }

    private void start(Entry entry) {
        boolean isNew = !entry.activity.wasStarted();
        entry.state = STARTED;
        entry.activity.performStart(isNew ? entry.saved : null);
        entry.saved = null;
    }

    private void pause(Entry entry) {
        entry.state = STARTED;
        entry.activity.performPause();
    }

    private void stop(Entry entry) {
        entry.state = CREATED;
        entry.activity.performStop();
    }

    private void destroy(Entry entry, boolean isChanging) {
        if (entry.state == RESUMED) {
            pause(entry);
        }
        if (entry.state == STARTED) {
            stop(entry);
        }
        entry.state = DESTROYED;
        entries.remove(entry);
        entry.activity.performDestroy(isChanging);
        Stage.get().removeAll(entry.activity);
    }

    /** Closes a screen and gives its result to the one that opened it. */
    public void finish(Activity activity, int result, Intent data) {
        handler.post(() -> {
            Entry entry = entry(activity);
            if (entry == null) {
                return;
            }
            boolean wasTop = entry == top();
            if (entry.state == RESUMED) {
                pause(entry);
            }
            if (entry.caller != null && entry.code >= 0 && entry.caller.state != DESTROYED) {
                Activity caller = entry.caller.activity;
                if (entry.caller.state < STARTED && wasTop) {
                    start(entry.caller);
                }
                caller.performResult(entry.code, result, data);
            }
            if (wasTop) {
                for (int i = entries.size() - 1; i >= 0; i--) {
                    if (entries.get(i) != entry && !entries.get(i).activity.isFinishing()) {
                        settle();
                        break;
                    }
                }
            }
            destroy(entry, false);
            if (entries.isEmpty()) {
                endSoon();
            }
        });
    }

    /** Closes a screen and all below it. */
    public void finishAll(Activity activity) {
        Entry entry = entry(activity);
        for (int i = entry == null ? -1 : entries.indexOf(entry); i >= 0; i--) {
            entries.get(i).activity.finish();
        }
    }

    /** Builds a screen anew, for example with other colors. */
    public void recreate(Activity activity) {
        handler.post(() -> {
            Entry entry = entry(activity);
            if (entry == null || activity.isFinishing()) {
                return;
            }
            int place = entries.indexOf(entry);
            Bundle saved = new Bundle();
            activity.performSave(saved);
            Object kept = activity.performRetain();
            Intent intent = activity.getIntent();
            destroy(entry, true);
            Activity.keep(kept);
            launch(entry.part, intent, entry.caller, entry.code, saved, place);
        });
    }

    private void endSoon() {
        handler.postDelayed(() -> {
            if (entries.isEmpty()) {
                end();
            }
        }, services.isEmpty() ? 0 : 5000);
    }

    private void end() {
        services.endAll();
        System.exit(0);
    }

    /** The user closed the window. */
    void close() {
        for (Entry entry : new ArrayList<>(entries)) {
            entry.activity.performSave(new Bundle());
        }
        for (int i = entries.size() - 1; i >= 0; i--) {
            destroy(entries.get(i), false);
        }
        end();
    }

    void focus(boolean hasFocus) {
        Entry top = top();
        if (top != null && !hasFocus) {
            top.activity.onUserInteraction();
        }
    }

    /** The window has another size or the desktop other colors. */
    void configure(Configuration now, boolean isOtherLook) {
        context.getResources().updateConfiguration(now, Resources.getSystem().getDisplayMetrics());
        context.setTheme(0);
        application.onConfigurationChanged(now);
        for (ComponentCallbacks listener : new ArrayList<>(listeners)) {
            listener.onConfigurationChanged(now);
        }
        for (Entry entry : new ArrayList<>(entries)) {
            ActivityInfo info = (ActivityInfo) entry.part.info;
            if (isOtherLook && (info.configChanges & ActivityInfo.CONFIG_UI_MODE) == 0) {
                recreate(entry.activity);
            } else {
                entry.activity.onConfigurationChanged(now);
            }
        }
    }

    // ---- Messages to everyone ----

    Intent listen(BroadcastReceiver receiver, IntentFilter filter, Handler handler) {
        if (receiver != null) {
            synchronized (receivers) {
                receivers.add(new Receiver(receiver, filter, handler));
            }
        }
        return filter.hasAction(Intent.ACTION_BATTERY_CHANGED) ? battery() : null;
    }

    private static Intent battery() {
        Intent intent = new Intent(Intent.ACTION_BATTERY_CHANGED);
        intent.putExtra("level", 100);
        intent.putExtra("scale", 100);
        intent.putExtra("status", 5);
        intent.putExtra("plugged", 1);
        intent.putExtra("present", true);
        return intent;
    }

    void stopListening(BroadcastReceiver receiver) {
        synchronized (receivers) {
            if (!receivers.removeIf(each -> each.receiver == receiver)) {
                throw new IllegalArgumentException("Receiver not registered: " + receiver);
            }
        }
    }

    void broadcast(Intent wanted, BroadcastReceiver last, Handler lastHandler) {
        Intent intent = new Intent(wanted);
        List<Receiver> all;
        synchronized (receivers) {
            all = new ArrayList<>(receivers);
        }
        for (Receiver each : all) {
            boolean isMeant = intent.getComponent() == null && each.filter.match(resolver, intent, false, "App") >= 0;
            if (isMeant) {
                (each.handler == null ? handler : each.handler).post(() -> each.receiver.onReceive(context
                        .getApplicationContext(), intent));
            }
        }
        for (Manifest.Part part : manifest.receivers) {
            boolean isMeant = intent.getComponent() != null ? intent.getComponent().getClassName().equals(
                    part.info.name) : intent.getAction() != null && matches(part, intent);
            if (isMeant) {
                handler.post(() -> ((BroadcastReceiver) make(part.info.name)).onReceive(context
                        .getApplicationContext(), intent));
            }
        }
        if (last != null) {
            (lastHandler == null ? handler : lastHandler).post(() -> last.onReceive(context.getApplicationContext(),
                    intent));
        }
    }

    private boolean matches(Manifest.Part part, Intent intent) {
        for (IntentFilter filter : part.filters) {
            if (filter.match(resolver, intent, false, "App") >= 0) {
                return true;
            }
        }
        return false;
    }
}

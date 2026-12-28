package uno;

import android.app.ActivityManager;
import android.app.AlarmManager;
import android.app.NotificationManager;
import android.content.BroadcastReceiver;
import android.content.ClipboardManager;
import android.content.ComponentCallbacks;
import android.content.ComponentName;
import android.content.ContentResolver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.IntentSender;
import android.content.ServiceConnection;
import android.content.SharedPreferences;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.content.res.AssetManager;
import android.content.res.Configuration;
import android.content.res.Resources;
import android.os.Bundle;
import android.os.Environment;
import android.os.Handler;
import android.os.Looper;
import android.os.PowerManager;
import android.os.Vibrator;
import android.view.LayoutInflater;
import android.view.WindowManager;
import android.view.accessibility.AccessibilityManager;
import android.view.autofill.AutofillManager;
import android.view.inputmethod.InputMethodManager;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.util.HashMap;
import java.util.Map;

/** The context below all others. It keeps everything of an app in the folder of that app. */
public final class AppContext extends Context {
    private static final Map<Class<?>, String> NAMES = new HashMap<>();
    private static final Map<String, Preferences> PREFERENCES = new HashMap<>();
    private static final Map<String, Object> SERVICES = new HashMap<>();

    static {
        NAMES.put(LayoutInflater.class, LAYOUT_INFLATER_SERVICE);
        NAMES.put(WindowManager.class, WINDOW_SERVICE);
        NAMES.put(InputMethodManager.class, INPUT_METHOD_SERVICE);
        NAMES.put(ClipboardManager.class, CLIPBOARD_SERVICE);
        NAMES.put(android.text.ClipboardManager.class, CLIPBOARD_SERVICE);
        NAMES.put(AccessibilityManager.class, ACCESSIBILITY_SERVICE);
        NAMES.put(ActivityManager.class, ACTIVITY_SERVICE);
        NAMES.put(AlarmManager.class, ALARM_SERVICE);
        NAMES.put(NotificationManager.class, NOTIFICATION_SERVICE);
        NAMES.put(PowerManager.class, POWER_SERVICE);
        NAMES.put(Vibrator.class, VIBRATOR_SERVICE);
        NAMES.put(AutofillManager.class, "autofill");
        NAMES.put(android.app.UiModeManager.class, UI_MODE_SERVICE);
        NAMES.put(android.app.KeyguardManager.class, KEYGUARD_SERVICE);
        NAMES.put(android.net.ConnectivityManager.class, CONNECTIVITY_SERVICE);
        NAMES.put(android.hardware.display.DisplayManager.class, DISPLAY_SERVICE);
    }

    private final App app;
    private final Resources resources;
    private Resources.Theme theme;
    private int themeId;

    AppContext(App app, Resources resources) {
        this.app = app;
        this.resources = resources;
    }

    @Override
    public AssetManager getAssets() {
        return resources.getAssets();
    }

    @Override
    public Resources getResources() {
        return resources;
    }

    @Override
    public PackageManager getPackageManager() {
        return app.packages();
    }

    @Override
    public ContentResolver getContentResolver() {
        return app.resolver();
    }

    @Override
    public Looper getMainLooper() {
        return Looper.getMainLooper();
    }

    @Override
    public Context getApplicationContext() {
        return app.application() == null ? this : app.application();
    }

    @Override
    public void registerComponentCallbacks(ComponentCallbacks callback) {
        app.listeners().add(callback);
    }

    @Override
    public void unregisterComponentCallbacks(ComponentCallbacks callback) {
        app.listeners().remove(callback);
    }

    @Override
    public void setTheme(int id) {
        themeId = id;
        theme = null;
    }

    @Override
    public Resources.Theme getTheme() {
        if (theme == null) {
            theme = resources.newTheme();
            int id = themeId != 0 ? themeId : getApplicationInfo().theme;
            theme.applyStyle(id != 0 ? id : android.R.style.Theme_DeviceDefault_Light_DarkActionBar, true);
        }
        return theme;
    }

    @Override
    public ClassLoader getClassLoader() {
        return ClassLoader.getSystemClassLoader();
    }

    @Override
    public String getPackageName() {
        return app.manifest().app.packageName;
    }

    @Override
    public ApplicationInfo getApplicationInfo() {
        return app.manifest().app.applicationInfo;
    }

    @Override
    public String getPackageResourcePath() {
        return getApplicationInfo().sourceDir;
    }

    @Override
    public String getPackageCodePath() {
        return getApplicationInfo().sourceDir;
    }

    // ---- Files ----

    private File folder(String name) {
        File folder = new File(getDataDir(), name);
        folder.mkdirs();
        return folder;
    }

    private static File file(File folder, String name) {
        if (name.indexOf('/') >= 0) {
            throw new IllegalArgumentException("File " + name + " contains a path separator");
        }
        return new File(folder, name);
    }

    @Override
    public SharedPreferences getSharedPreferences(String name, int mode) {
        synchronized (PREFERENCES) {
            return PREFERENCES.computeIfAbsent(String.valueOf(name), each -> new Preferences(file(folder(
                    "shared_prefs"), each)));
        }
    }

    @Override
    public boolean moveSharedPreferencesFrom(Context from, String name) {
        return true;
    }

    @Override
    public boolean deleteSharedPreferences(String name) {
        synchronized (PREFERENCES) {
            Preferences known = PREFERENCES.remove(name);
            if (known != null) {
                known.edit().clear().commit();
            }
        }
        return file(folder("shared_prefs"), name).delete();
    }

    @Override
    public FileInputStream openFileInput(String name) throws FileNotFoundException {
        return new FileInputStream(getFileStreamPath(name));
    }

    @Override
    public FileOutputStream openFileOutput(String name, int mode) throws FileNotFoundException {
        return new FileOutputStream(getFileStreamPath(name), (mode & MODE_APPEND) != 0);
    }

    @Override
    public boolean deleteFile(String name) {
        return getFileStreamPath(name).delete();
    }

    @Override
    public File getFileStreamPath(String name) {
        return file(getFilesDir(), name);
    }

    @Override
    public File getDataDir() {
        return new File(getApplicationInfo().dataDir);
    }

    @Override
    public File getFilesDir() {
        return folder("files");
    }

    @Override
    public File getNoBackupFilesDir() {
        return folder("no_backup");
    }

    @Override
    public File getExternalFilesDir(String kind) {
        File folder = folder("external");
        if (kind != null) {
            folder = new File(folder, kind);
            folder.mkdirs();
        }
        return folder;
    }

    @Override
    public File[] getExternalFilesDirs(String kind) {
        return new File[] {getExternalFilesDir(kind)};
    }

    @Override
    public File getObbDir() {
        return folder("obb");
    }

    @Override
    public File[] getObbDirs() {
        return new File[] {getObbDir()};
    }

    @Override
    public File getCacheDir() {
        return folder("cache");
    }

    @Override
    public File getCodeCacheDir() {
        return folder("code_cache");
    }

    @Override
    public File getExternalCacheDir() {
        return folder("external_cache");
    }

    @Override
    public File[] getExternalCacheDirs() {
        return new File[] {getExternalCacheDir()};
    }

    @Override
    public File[] getExternalMediaDirs() {
        return new File[] {folder("media")};
    }

    @Override
    public String[] fileList() {
        String[] names = getFilesDir().list();
        return names == null ? new String[0] : names;
    }

    @Override
    public File getDir(String name, int mode) {
        return folder("app_" + name);
    }

    @Override
    public boolean moveDatabaseFrom(Context from, String name) {
        return true;
    }

    @Override
    public boolean deleteDatabase(String name) {
        return getDatabasePath(name).delete();
    }

    @Override
    public File getDatabasePath(String name) {
        return name.startsWith("/") ? new File(name) : file(folder("databases"), name);
    }

    @Override
    public String[] databaseList() {
        String[] names = folder("databases").list();
        return names == null ? new String[0] : names;
    }

    // ---- Other parts of the app ----

    @Override
    public void startActivity(Intent intent) {
        startActivity(intent, null);
    }

    @Override
    public void startActivity(Intent intent, Bundle options) {
        app.start(null, intent, -1);
    }

    @Override
    public void startActivities(Intent[] intents) {
        startActivities(intents, null);
    }

    @Override
    public void startActivities(Intent[] intents, Bundle options) {
        for (Intent intent : intents) {
            startActivity(intent, options);
        }
    }

    @Override
    public void startIntentSender(IntentSender sender, Intent fill, int mask, int values, int extra)
            throws IntentSender.SendIntentException {
        startIntentSender(sender, fill, mask, values, extra, null);
    }

    @Override
    public void startIntentSender(IntentSender sender, Intent fill, int mask, int values, int extra, Bundle options)
            throws IntentSender.SendIntentException {
        sender.sendIntent(this, 0, fill, (IntentSender.OnFinished) null, null);
    }

    @Override
    public void sendBroadcast(Intent intent) {
        app.broadcast(intent, null, null);
    }

    @Override
    public void sendBroadcast(Intent intent, String permission) {
        app.broadcast(intent, null, null);
    }

    @Override
    public void sendOrderedBroadcast(Intent intent, String permission) {
        app.broadcast(intent, null, null);
    }

    @Override
    public void sendOrderedBroadcast(Intent intent, String permission, BroadcastReceiver last, Handler handler,
            int code, String data, Bundle extras) {
        app.broadcast(intent, last, handler);
    }

    @Override
    public void sendStickyBroadcast(Intent intent) {
        app.broadcast(intent, null, null);
    }

    @Override
    public Intent registerReceiver(BroadcastReceiver receiver, IntentFilter filter) {
        return app.listen(receiver, filter, null);
    }

    @Override
    public Intent registerReceiver(BroadcastReceiver receiver, IntentFilter filter, int flags) {
        return app.listen(receiver, filter, null);
    }

    @Override
    public Intent registerReceiver(BroadcastReceiver receiver, IntentFilter filter, String permission,
            Handler handler) {
        return app.listen(receiver, filter, handler);
    }

    @Override
    public Intent registerReceiver(BroadcastReceiver receiver, IntentFilter filter, String permission,
            Handler handler, int flags) {
        return app.listen(receiver, filter, handler);
    }

    @Override
    public void unregisterReceiver(BroadcastReceiver receiver) {
        app.stopListening(receiver);
    }

    @Override
    public ComponentName startService(Intent intent) {
        return app.services().start(intent);
    }

    @Override
    public ComponentName startForegroundService(Intent intent) {
        return app.services().start(intent);
    }

    @Override
    public boolean stopService(Intent intent) {
        return app.services().stop(intent);
    }

    @Override
    public boolean bindService(Intent intent, ServiceConnection connection, int flags) {
        return app.services().bind(intent, connection);
    }

    @Override
    public void unbindService(ServiceConnection connection) {
        app.services().unbind(connection);
    }

    // ---- What the system does for apps ----

    @Override
    public Object getSystemService(String name) {
        if (name.equals(LAYOUT_INFLATER_SERVICE)) {
            return new Inflater(this);
        }
        synchronized (SERVICES) {
            return SERVICES.computeIfAbsent(name, this::make);
        }
    }

    private Object make(String name) {
        switch (name) {
            case WINDOW_SERVICE:
                return new WindowList(null);
            case INPUT_METHOD_SERVICE:
                return new InputMethodManager();
            case CLIPBOARD_SERVICE:
                return new ClipboardManager();
            case ACCESSIBILITY_SERVICE:
                return new AccessibilityManager();
            case ACTIVITY_SERVICE:
                return new ActivityManager();
            case ALARM_SERVICE:
                return new AlarmManager();
            case NOTIFICATION_SERVICE:
                return new NotificationManager();
            case POWER_SERVICE:
                return new PowerManager();
            case VIBRATOR_SERVICE:
                return new Vibrator();
            case "autofill":
                return new AutofillManager();
            case UI_MODE_SERVICE:
                return new android.app.UiModeManager();
            case KEYGUARD_SERVICE:
                return new android.app.KeyguardManager();
            case CONNECTIVITY_SERVICE:
                return new android.net.ConnectivityManager();
            case DISPLAY_SERVICE:
                return new android.hardware.display.DisplayManager();
            default:
                return null;
        }
    }

    @Override
    public String getSystemServiceName(Class<?> kind) {
        return NAMES.get(kind);
    }

    @Override
    public int checkPermission(String permission, int process, int user) {
        return checkSelfPermission(permission);
    }

    @Override
    public int checkSelfPermission(String permission) {
        return app.permissions().has(permission) ? PackageManager.PERMISSION_GRANTED
                : PackageManager.PERMISSION_DENIED;
    }

    @Override
    public Context createPackageContext(String name, int flags) throws PackageManager.NameNotFoundException {
        if (!name.equals(getPackageName())) {
            throw new PackageManager.NameNotFoundException(name);
        }
        return new AppContext(app, resources);
    }

    @Override
    public Context createConfigurationContext(Configuration configuration) {
        Configuration both = new Configuration(resources.getConfiguration());
        both.updateFrom(configuration);
        return new AppContext(app, new Resources(resources.getAssets(), resources.getDisplayMetrics(), both));
    }

    @Override
    public Context createDeviceProtectedStorageContext() {
        return this;
    }

    @Override
    public boolean isDeviceProtectedStorage() {
        return false;
    }

    static File apps() {
        return new File(Environment.getExternalStorageDirectory(), "Apps");
    }
}

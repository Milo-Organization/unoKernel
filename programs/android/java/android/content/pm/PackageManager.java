package android.content.pm;

import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.res.Resources;
import android.graphics.drawable.Drawable;
import android.os.Bundle;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import uno.Manifest;

/** Only knows the app itself. Other apps are none of its business. */
public class PackageManager {
    public static class NameNotFoundException extends android.util.AndroidException {
        public NameNotFoundException() {
        }

        public NameNotFoundException(String name) {
            super(name);
        }
    }

    public static class PackageInfoFlags {
        public static PackageInfoFlags of(long value) {
            return new PackageInfoFlags();
        }
    }

    public static class ApplicationInfoFlags {
        public static ApplicationInfoFlags of(long value) {
            return new ApplicationInfoFlags();
        }
    }

    public static class ComponentInfoFlags {
        public static ComponentInfoFlags of(long value) {
            return new ComponentInfoFlags();
        }
    }

    public static class ResolveInfoFlags {
        public static ResolveInfoFlags of(long value) {
            return new ResolveInfoFlags();
        }
    }

    public static final int PERMISSION_GRANTED = 0;
    public static final int PERMISSION_DENIED = -1;
    public static final int GET_ACTIVITIES = 1;
    public static final int GET_RECEIVERS = 2;
    public static final int GET_SERVICES = 4;
    public static final int GET_PROVIDERS = 8;
    public static final int GET_SIGNATURES = 0x40;
    public static final int GET_META_DATA = 0x80;
    public static final int GET_PERMISSIONS = 0x1000;
    public static final int GET_SIGNING_CERTIFICATES = 0x08000000;
    public static final int MATCH_DEFAULT_ONLY = 0x10000;
    public static final int MATCH_ALL = 0x20000;
    public static final int MATCH_DISABLED_COMPONENTS = 0x200;
    public static final int MATCH_UNINSTALLED_PACKAGES = 0x2000;
    public static final int COMPONENT_ENABLED_STATE_DEFAULT = 0;
    public static final int COMPONENT_ENABLED_STATE_ENABLED = 1;
    public static final int COMPONENT_ENABLED_STATE_DISABLED = 2;
    public static final int DONT_KILL_APP = 1;
    public static final String FEATURE_TOUCHSCREEN = "android.hardware.touchscreen";
    public static final String FEATURE_CAMERA = "android.hardware.camera";
    public static final String FEATURE_CAMERA_ANY = "android.hardware.camera.any";
    public static final String FEATURE_CAMERA_FLASH = "android.hardware.camera.flash";
    public static final String FEATURE_BLUETOOTH = "android.hardware.bluetooth";
    public static final String FEATURE_BLUETOOTH_LE = "android.hardware.bluetooth_le";
    public static final String FEATURE_WIFI = "android.hardware.wifi";
    public static final String FEATURE_MICROPHONE = "android.hardware.microphone";
    public static final String FEATURE_FINGERPRINT = "android.hardware.fingerprint";
    public static final String FEATURE_PC = "android.hardware.type.pc";
    public static final String FEATURE_WATCH = "android.hardware.type.watch";
    public static final String FEATURE_LEANBACK = "android.software.leanback";
    public static final String FEATURE_TELEVISION = "android.hardware.type.television";
    public static final String FEATURE_AUTOMOTIVE = "android.hardware.type.automotive";
    public static final String FEATURE_PICTURE_IN_PICTURE = "android.software.picture_in_picture";
    public static final String FEATURE_FREEFORM_WINDOW_MANAGEMENT = "android.software.freeform_window_management";

    private final Context context;
    private final Manifest manifest;

    public PackageManager(Context context, Manifest manifest) {
        this.context = context;
        this.manifest = manifest;
    }

    private void check(String name) throws NameNotFoundException {
        if (!manifest.app.packageName.equals(name)) {
            throw new NameNotFoundException(name);
        }
    }

    public PackageInfo getPackageInfo(String name, int flags) throws NameNotFoundException {
        check(name);
        return manifest.app;
    }

    public PackageInfo getPackageInfo(String name, PackageInfoFlags flags) throws NameNotFoundException {
        return getPackageInfo(name, 0);
    }

    public ApplicationInfo getApplicationInfo(String name, int flags) throws NameNotFoundException {
        check(name);
        return manifest.app.applicationInfo;
    }

    public ApplicationInfo getApplicationInfo(String name, ApplicationInfoFlags flags) throws NameNotFoundException {
        return getApplicationInfo(name, 0);
    }

    private static ComponentInfo find(List<Manifest.Part> all, ComponentName name) throws NameNotFoundException {
        for (Manifest.Part part : all) {
            if (part.info.name.equals(name.getClassName())) {
                return part.info;
            }
        }
        throw new NameNotFoundException(name.toString());
    }

    public ActivityInfo getActivityInfo(ComponentName name, int flags) throws NameNotFoundException {
        return (ActivityInfo) find(manifest.activities, name);
    }

    public ActivityInfo getActivityInfo(ComponentName name, ComponentInfoFlags flags) throws NameNotFoundException {
        return getActivityInfo(name, 0);
    }

    public ServiceInfo getServiceInfo(ComponentName name, int flags) throws NameNotFoundException {
        return (ServiceInfo) find(manifest.services, name);
    }

    public ActivityInfo getReceiverInfo(ComponentName name, int flags) throws NameNotFoundException {
        return (ActivityInfo) find(manifest.receivers, name);
    }

    public ProviderInfo getProviderInfo(ComponentName name, int flags) throws NameNotFoundException {
        return (ProviderInfo) find(manifest.providers, name);
    }

    public ProviderInfo getProviderInfo(ComponentName name, ComponentInfoFlags flags) throws NameNotFoundException {
        return getProviderInfo(name, 0);
    }

    public ProviderInfo resolveContentProvider(String authority, int flags) {
        for (Manifest.Part part : manifest.providers) {
            if (authority.equals(((ProviderInfo) part.info).authority)) {
                return (ProviderInfo) part.info;
            }
        }
        return null;
    }

    public List<ResolveInfo> queryIntentActivities(Intent intent, int flags) {
        List<ResolveInfo> result = new ArrayList<>();
        for (Manifest.Part part : manifest.find(manifest.activities, intent, manifest.app.packageName)) {
            ResolveInfo info = new ResolveInfo();
            info.activityInfo = (ActivityInfo) part.info;
            result.add(info);
        }
        return result;
    }

    public List<ResolveInfo> queryIntentActivities(Intent intent, ResolveInfoFlags flags) {
        return queryIntentActivities(intent, 0);
    }

    public ResolveInfo resolveActivity(Intent intent, int flags) {
        List<ResolveInfo> all = queryIntentActivities(intent, flags);
        return all.isEmpty() ? null : all.get(0);
    }

    public ResolveInfo resolveActivity(Intent intent, ResolveInfoFlags flags) {
        return resolveActivity(intent, 0);
    }

    public List<ResolveInfo> queryIntentServices(Intent intent, int flags) {
        List<ResolveInfo> result = new ArrayList<>();
        for (Manifest.Part part : manifest.find(manifest.services, intent, manifest.app.packageName)) {
            ResolveInfo info = new ResolveInfo();
            info.serviceInfo = (ServiceInfo) part.info;
            result.add(info);
        }
        return result;
    }

    public ResolveInfo resolveService(Intent intent, int flags) {
        List<ResolveInfo> all = queryIntentServices(intent, flags);
        return all.isEmpty() ? null : all.get(0);
    }

    public List<ResolveInfo> queryBroadcastReceivers(Intent intent, int flags) {
        List<ResolveInfo> result = new ArrayList<>();
        for (Manifest.Part part : manifest.find(manifest.receivers, intent, manifest.app.packageName)) {
            ResolveInfo info = new ResolveInfo();
            info.activityInfo = (ActivityInfo) part.info;
            result.add(info);
        }
        return result;
    }

    public List<PackageInfo> getInstalledPackages(int flags) {
        return new ArrayList<>(Collections.singletonList(manifest.app));
    }

    public List<ApplicationInfo> getInstalledApplications(int flags) {
        return new ArrayList<>(Collections.singletonList(manifest.app.applicationInfo));
    }

    public Intent getLaunchIntentForPackage(String name) {
        Manifest.Part first = manifest.first();
        return first == null || !manifest.app.packageName.equals(name) ? null : new Intent(Intent.ACTION_MAIN)
                .addCategory(Intent.CATEGORY_LAUNCHER).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                .setClassName(name, first.info.name);
    }

    public CharSequence getApplicationLabel(ApplicationInfo info) {
        return info.loadLabel(this);
    }

    public Drawable getApplicationIcon(ApplicationInfo info) {
        return info.loadIcon(this);
    }

    public Drawable getApplicationIcon(String name) throws NameNotFoundException {
        return getApplicationInfo(name, 0).loadIcon(this);
    }

    public Drawable getActivityIcon(ComponentName name) throws NameNotFoundException {
        return getActivityInfo(name, 0).loadIcon(this);
    }

    public Drawable getDefaultActivityIcon() {
        return Resources.getSystem().getDrawable(uno.R.drawable.look_app);
    }

    public CharSequence getText(String owner, int id, ApplicationInfo info) {
        return context.getResources().getText(id);
    }

    public Drawable getDrawable(String owner, int id, ApplicationInfo info) {
        return context.getResources().getDrawable(id);
    }

    public Resources getResourcesForApplication(String name) throws NameNotFoundException {
        check(name);
        return context.getResources();
    }

    public Resources getResourcesForApplication(ApplicationInfo info) {
        return context.getResources();
    }

    public int checkPermission(String permission, String name) {
        return context.checkSelfPermission(permission);
    }

    public int checkSignatures(String one, String two) {
        return one.equals(two) ? 0 : -3;
    }

    public String[] getPackagesForUid(int user) {
        return new String[] {manifest.app.packageName};
    }

    public String getNameForUid(int user) {
        return manifest.app.packageName;
    }

    public String getInstallerPackageName(String name) {
        return null;
    }

    public boolean hasSystemFeature(String name) {
        return name.equals(FEATURE_PC) || name.equals(FEATURE_TOUCHSCREEN) || name.equals(FEATURE_WIFI)
                || name.equals(FEATURE_FREEFORM_WINDOW_MANAGEMENT);
    }

    public boolean hasSystemFeature(String name, int version) {
        return hasSystemFeature(name);
    }

    public FeatureInfo[] getSystemAvailableFeatures() {
        return new FeatureInfo[0];
    }

    public boolean isSafeMode() {
        return false;
    }

    public boolean canRequestPackageInstalls() {
        return false;
    }

    public void setComponentEnabledSetting(ComponentName name, int state, int flags) {
        for (List<Manifest.Part> all : java.util.Arrays.asList(manifest.activities, manifest.services,
                manifest.receivers)) {
            for (Manifest.Part part : all) {
                if (part.info.name.equals(name.getClassName())) {
                    part.info.enabled = state != COMPONENT_ENABLED_STATE_DISABLED;
                }
            }
        }
    }

    public int getComponentEnabledSetting(ComponentName name) {
        return COMPONENT_ENABLED_STATE_DEFAULT;
    }

    public Bundle getMetaData() {
        return manifest.app.applicationInfo.metaData;
    }
}


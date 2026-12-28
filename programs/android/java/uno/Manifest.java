package uno;

import android.content.ComponentName;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.ActivityInfo;
import android.content.pm.ApplicationInfo;
import android.content.pm.ComponentInfo;
import android.content.pm.PackageInfo;
import android.content.pm.ProviderInfo;
import android.content.pm.ServiceInfo;
import android.os.Bundle;
import android.util.TypedValue;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

/** What the app says about itself. */
public final class Manifest {
    /** A part of the app, and which intents it is there for. */
    public static final class Part {
        public final ComponentInfo info;
        /** What it really is, if this is only another name. */
        public final String target;
        public final List<IntentFilter> filters = new ArrayList<>();

        Part(ComponentInfo info, String target) {
            this.info = info;
            this.target = target;
        }
    }

    public final PackageInfo app = new PackageInfo();
    public final List<Part> activities = new ArrayList<>();
    public final List<Part> services = new ArrayList<>();
    public final List<Part> receivers = new ArrayList<>();
    public final List<Part> providers = new ArrayList<>();

    /** Reads the manifest of the system, which is 0, or of the app, which is 1. */
    public Manifest(int number) throws XmlPullParserException {
        XmlFile file = XmlFile.open(number, "AndroidManifest.xml");
        if (file == null) {
            throw new XmlPullParserException("The app has no manifest.");
        }
        ApplicationInfo application = new ApplicationInfo();
        app.applicationInfo = application;
        List<String> permissions = new ArrayList<>();
        Part part = null;
        IntentFilter filter = null;
        for (int event = file.next(); event != XmlPullParser.END_DOCUMENT; event = file.next()) {
            if (event == XmlPullParser.END_TAG) {
                String name = file.getName();
                part = file.getDepth() == 3 ? null : part;
                filter = name.equals("intent-filter") ? null : filter;
            }
            if (event != XmlPullParser.START_TAG) {
                continue;
            }
            Map<String, Integer> places = new HashMap<>();
            for (int i = 0; i < file.getAttributeCount(); i++) {
                places.put(file.getAttributeName(i), i);
            }
            Reader reader = new Reader(file, places);
            switch (file.getName()) {
                case "manifest":
                    app.packageName = reader.text("package", "");
                    app.versionCode = reader.number("versionCode", 0);
                    app.versionName = reader.text("versionName", null);
                    application.packageName = app.packageName;
                    application.processName = app.packageName;
                    break;
                case "uses-sdk":
                    application.minSdkVersion = reader.number("minSdkVersion", 1);
                    application.targetSdkVersion = reader.number("targetSdkVersion", application.minSdkVersion);
                    break;
                case "uses-permission":
                    permissions.add(reader.text("name", ""));
                    break;
                case "application":
                    reader.common(application);
                    application.theme = reader.resource("theme");
                    application.className = reader.className("name", app.packageName);
                    application.name = application.className;
                    application.flags = ApplicationInfo.FLAG_HAS_CODE | ApplicationInfo.FLAG_INSTALLED
                            | (reader.flag("debuggable", false) ? ApplicationInfo.FLAG_DEBUGGABLE : 0)
                            | (reader.flag("supportsRtl", false) ? ApplicationInfo.FLAG_SUPPORTS_RTL : 0);
                    break;
                case "activity":
                case "activity-alias":
                    ActivityInfo activity = new ActivityInfo();
                    activity.theme = reader.resource("theme");
                    activity.launchMode = reader.number("launchMode", 0);
                    activity.configChanges = reader.number("configChanges", 0);
                    activity.softInputMode = reader.number("windowSoftInputMode", 0);
                    activity.screenOrientation = reader.number("screenOrientation", -1);
                    activity.taskAffinity = reader.text("taskAffinity", app.packageName);
                    activity.parentActivityName = reader.className("parentActivityName", app.packageName);
                    part = add(activities, activity, reader, reader.className("targetActivity", app.packageName));
                    if (activity.theme == 0 && part.target != null) {
                        for (Part each : activities) {
                            if (each.info.name.equals(part.target)) {
                                activity.theme = ((ActivityInfo) each.info).theme;
                            }
                        }
                    }
                    break;
                case "service":
                    part = add(services, new ServiceInfo(), reader, null);
                    break;
                case "receiver":
                    part = add(receivers, new ActivityInfo(), reader, null);
                    break;
                case "provider":
                    ProviderInfo provider = new ProviderInfo();
                    provider.authority = reader.text("authorities", null);
                    provider.initOrder = reader.number("initOrder", 0);
                    provider.grantUriPermissions = reader.flag("grantUriPermissions", false);
                    part = add(providers, provider, reader, null);
                    break;
                case "meta-data":
                    Bundle data = part != null ? part.info.metaData : application.metaData;
                    int value = places.containsKey("resource") ? places.get("resource") : places.getOrDefault("value",
                            -1);
                    if (value >= 0) {
                        reader.put(data, reader.text("name", ""), value, places.containsKey("resource"));
                    }
                    break;
                case "intent-filter":
                    if (part != null) {
                        filter = new IntentFilter();
                        filter.setPriority(reader.number("priority", 0));
                        part.filters.add(filter);
                    }
                    break;
                case "action":
                case "category":
                case "data":
                    if (filter != null) {
                        reader.describe(filter);
                    }
                    break;
                default:
            }
        }
        app.requestedPermissions = permissions.toArray(new String[0]);
    }

    private Part add(List<Part> all, ComponentInfo info, Reader reader, String target) {
        reader.common(info);
        info.applicationInfo = app.applicationInfo;
        info.name = reader.className("name", app.packageName);
        info.packageName = app.packageName;
        info.processName = app.packageName;
        info.exported = reader.flag("exported", false);
        info.enabled = reader.flag("enabled", true);
        Part part = new Part(info, target);
        all.add(part);
        return part;
    }

    /** Reads the attributes of one element. */
    private static final class Reader {
        private final XmlFile file;
        private final Map<String, Integer> places;

        Reader(XmlFile file, Map<String, Integer> places) {
            this.file = file;
            this.places = places;
        }

        private int[] value(int place) {
            int resource = file.getAttributeResourceValue(place, 0);
            return resource == 0 ? null : Packed.value(resource, null);
        }

        String text(String name, String fallback) {
            Integer place = places.get(name);
            if (place == null) {
                return fallback;
            }
            int[] value = value(place);
            return value == null ? file.getAttributeValue(place) : Values.text(value, 0, null);
        }

        int number(String name, int fallback) {
            Integer place = places.get(name);
            if (place == null) {
                return fallback;
            }
            int[] value = value(place);
            return value == null ? file.getAttributeIntValue(place, fallback) : value[Packed.DATA];
        }

        boolean flag(String name, boolean fallback) {
            return number(name, fallback ? 1 : 0) != 0;
        }

        int resource(String name) {
            Integer place = places.get(name);
            return place == null ? 0 : file.getAttributeResourceValue(place, 0);
        }

        String className(String name, String owner) {
            String text = text(name, null);
            return text == null ? null : text.startsWith(".") ? owner + text : text.indexOf('.') < 0 ? owner + "."
                    + text : text;
        }

        void common(android.content.pm.PackageItemInfo info) {
            info.labelRes = resource("label");
            info.nonLocalizedLabel = info.labelRes == 0 ? text("label", null) : null;
            info.icon = resource("icon");
            info.logo = resource("logo");
            info.banner = resource("banner");
            info.metaData = new Bundle();
        }

        void put(Bundle data, String name, int place, boolean isResource) {
            if (isResource) {
                data.putInt(name, file.getAttributeResourceValue(place, 0));
                return;
            }
            int[] value = value(place);
            TypedValue typed = new TypedValue();
            if (value != null) {
                Values.fill(typed, value, 0, null);
            }
            int kind = typed.type;
            if (value == null) {
                String text = file.getAttributeValue(place);
                if (file.getAttributeIntValue(place, 0) == file.getAttributeIntValue(place, 1)) {
                    boolean isFlag = "true".equals(text) || "false".equals(text);
                    if (isFlag) {
                        data.putBoolean(name, file.getAttributeBooleanValue(place, false));
                    } else {
                        data.putInt(name, file.getAttributeIntValue(place, 0));
                    }
                } else if (file.getAttributeFloatValue(place, 0) == file.getAttributeFloatValue(place, 1)) {
                    data.putFloat(name, file.getAttributeFloatValue(place, 0));
                } else {
                    data.putString(name, text);
                }
            } else if (kind == TypedValue.TYPE_STRING) {
                data.putString(name, typed.string.toString());
            } else if (kind == TypedValue.TYPE_INT_BOOLEAN) {
                data.putBoolean(name, typed.data != 0);
            } else if (kind == TypedValue.TYPE_FLOAT) {
                data.putFloat(name, typed.getFloat());
            } else {
                data.putInt(name, typed.data);
            }
        }

        void describe(IntentFilter filter) {
            String name = text("name", null);
            if (file.getName().equals("action")) {
                filter.addAction(name);
            } else if (file.getName().equals("category")) {
                filter.addCategory(name);
            } else {
                if (places.containsKey("scheme")) {
                    filter.addDataScheme(text("scheme", ""));
                }
                if (places.containsKey("host")) {
                    filter.addDataAuthority(text("host", ""), text("port", null));
                }
                if (places.containsKey("mimeType")) {
                    filter.addType(text("mimeType", ""));
                }
            }
        }
    }

    private static Part find(List<Part> all, String name) {
        for (Part part : all) {
            if (part.info.name.equals(name)) {
                return part;
            }
        }
        return null;
    }

    /** The parts that an intent is for, the ones with the highest priority first. */
    public List<Part> find(List<Part> all, Intent intent, String owner) {
        List<Part> result = new ArrayList<>();
        ComponentName wanted = intent.getComponent();
        if (wanted != null) {
            Part part = wanted.getPackageName().equals(owner) ? find(all, wanted.getClassName()) : null;
            if (part != null) {
                result.add(part);
            }
            return result;
        }
        if (intent.getPackage() != null && !intent.getPackage().equals(owner)) {
            return result;
        }
        for (Part part : all) {
            for (IntentFilter filter : part.filters) {
                if (filter.match(intent.getAction(), intent.getType(), intent.getScheme(), intent.getData(),
                        intent.getCategories(), "uno") >= 0) {
                    result.add(part);
                    break;
                }
            }
        }
        return result;
    }

    public Part activity(String name) {
        return find(activities, name);
    }

    /** What opens when someone starts the app. */
    public Part first() {
        for (Part part : activities) {
            for (IntentFilter filter : part.filters) {
                if (filter.hasAction(Intent.ACTION_MAIN) && filter.hasCategory(Intent.CATEGORY_LAUNCHER)) {
                    return part;
                }
            }
        }
        return activities.isEmpty() ? null : activities.get(0);
    }
}

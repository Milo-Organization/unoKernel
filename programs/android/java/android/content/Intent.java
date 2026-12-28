package android.content;

import android.net.Uri;
import android.os.Bundle;
import android.os.Parcelable;
import java.io.Serializable;
import java.util.ArrayList;
import java.util.LinkedHashSet;
import java.util.Set;

public class Intent implements Parcelable, Cloneable {
    public static final String ACTION_MAIN = "android.intent.action.MAIN";
    public static final String ACTION_VIEW = "android.intent.action.VIEW";
    public static final String ACTION_DEFAULT = ACTION_VIEW;
    public static final String ACTION_EDIT = "android.intent.action.EDIT";
    public static final String ACTION_PICK = "android.intent.action.PICK";
    public static final String ACTION_INSERT = "android.intent.action.INSERT";
    public static final String ACTION_DELETE = "android.intent.action.DELETE";
    public static final String ACTION_CHOOSER = "android.intent.action.CHOOSER";
    public static final String ACTION_GET_CONTENT = "android.intent.action.GET_CONTENT";
    public static final String ACTION_OPEN_DOCUMENT = "android.intent.action.OPEN_DOCUMENT";
    public static final String ACTION_OPEN_DOCUMENT_TREE = "android.intent.action.OPEN_DOCUMENT_TREE";
    public static final String ACTION_CREATE_DOCUMENT = "android.intent.action.CREATE_DOCUMENT";
    public static final String ACTION_DIAL = "android.intent.action.DIAL";
    public static final String ACTION_CALL = "android.intent.action.CALL";
    public static final String ACTION_SEND = "android.intent.action.SEND";
    public static final String ACTION_SENDTO = "android.intent.action.SENDTO";
    public static final String ACTION_SEND_MULTIPLE = "android.intent.action.SEND_MULTIPLE";
    public static final String ACTION_SEARCH = "android.intent.action.SEARCH";
    public static final String ACTION_WEB_SEARCH = "android.intent.action.WEB_SEARCH";
    public static final String ACTION_PROCESS_TEXT = "android.intent.action.PROCESS_TEXT";
    public static final String ACTION_SCREEN_ON = "android.intent.action.SCREEN_ON";
    public static final String ACTION_SCREEN_OFF = "android.intent.action.SCREEN_OFF";
    public static final String ACTION_USER_PRESENT = "android.intent.action.USER_PRESENT";
    public static final String ACTION_TIME_TICK = "android.intent.action.TIME_TICK";
    public static final String ACTION_TIME_CHANGED = "android.intent.action.TIME_SET";
    public static final String ACTION_DATE_CHANGED = "android.intent.action.DATE_CHANGED";
    public static final String ACTION_TIMEZONE_CHANGED = "android.intent.action.TIMEZONE_CHANGED";
    public static final String ACTION_BOOT_COMPLETED = "android.intent.action.BOOT_COMPLETED";
    public static final String ACTION_LOCKED_BOOT_COMPLETED = "android.intent.action.LOCKED_BOOT_COMPLETED";
    public static final String ACTION_MY_PACKAGE_REPLACED = "android.intent.action.MY_PACKAGE_REPLACED";
    public static final String ACTION_PACKAGE_ADDED = "android.intent.action.PACKAGE_ADDED";
    public static final String ACTION_PACKAGE_REMOVED = "android.intent.action.PACKAGE_REMOVED";
    public static final String ACTION_PACKAGE_REPLACED = "android.intent.action.PACKAGE_REPLACED";
    public static final String ACTION_BATTERY_CHANGED = "android.intent.action.BATTERY_CHANGED";
    public static final String ACTION_BATTERY_LOW = "android.intent.action.BATTERY_LOW";
    public static final String ACTION_POWER_CONNECTED = "android.intent.action.ACTION_POWER_CONNECTED";
    public static final String ACTION_POWER_DISCONNECTED = "android.intent.action.ACTION_POWER_DISCONNECTED";
    public static final String ACTION_HEADSET_PLUG = "android.intent.action.HEADSET_PLUG";
    public static final String ACTION_CONFIGURATION_CHANGED = "android.intent.action.CONFIGURATION_CHANGED";
    public static final String ACTION_LOCALE_CHANGED = "android.intent.action.LOCALE_CHANGED";
    public static final String ACTION_CLOSE_SYSTEM_DIALOGS = "android.intent.action.CLOSE_SYSTEM_DIALOGS";
    public static final String ACTION_MEDIA_BUTTON = "android.intent.action.MEDIA_BUTTON";
    public static final String ACTION_APPLICATION_PREFERENCES = "android.intent.action.APPLICATION_PREFERENCES";
    public static final String CATEGORY_DEFAULT = "android.intent.category.DEFAULT";
    public static final String CATEGORY_BROWSABLE = "android.intent.category.BROWSABLE";
    public static final String CATEGORY_LAUNCHER = "android.intent.category.LAUNCHER";
    public static final String CATEGORY_LEANBACK_LAUNCHER = "android.intent.category.LEANBACK_LAUNCHER";
    public static final String CATEGORY_HOME = "android.intent.category.HOME";
    public static final String CATEGORY_INFO = "android.intent.category.INFO";
    public static final String CATEGORY_OPENABLE = "android.intent.category.OPENABLE";
    public static final String CATEGORY_ALTERNATIVE = "android.intent.category.ALTERNATIVE";
    public static final String EXTRA_TEXT = "android.intent.extra.TEXT";
    public static final String EXTRA_HTML_TEXT = "android.intent.extra.HTML_TEXT";
    public static final String EXTRA_STREAM = "android.intent.extra.STREAM";
    public static final String EXTRA_EMAIL = "android.intent.extra.EMAIL";
    public static final String EXTRA_CC = "android.intent.extra.CC";
    public static final String EXTRA_BCC = "android.intent.extra.BCC";
    public static final String EXTRA_SUBJECT = "android.intent.extra.SUBJECT";
    public static final String EXTRA_TITLE = "android.intent.extra.TITLE";
    public static final String EXTRA_INTENT = "android.intent.extra.INTENT";
    public static final String EXTRA_INITIAL_INTENTS = "android.intent.extra.INITIAL_INTENTS";
    public static final String EXTRA_ALLOW_MULTIPLE = "android.intent.extra.ALLOW_MULTIPLE";
    public static final String EXTRA_MIME_TYPES = "android.intent.extra.MIME_TYPES";
    public static final String EXTRA_LOCAL_ONLY = "android.intent.extra.LOCAL_ONLY";
    public static final String EXTRA_KEY_EVENT = "android.intent.extra.KEY_EVENT";
    public static final String EXTRA_REFERRER = "android.intent.extra.REFERRER";
    public static final String EXTRA_PROCESS_TEXT = "android.intent.extra.PROCESS_TEXT";
    public static final int FLAG_GRANT_READ_URI_PERMISSION = 0x00000001;
    public static final int FLAG_GRANT_WRITE_URI_PERMISSION = 0x00000002;
    public static final int FLAG_GRANT_PERSISTABLE_URI_PERMISSION = 0x00000040;
    public static final int FLAG_ACTIVITY_NO_HISTORY = 0x40000000;
    public static final int FLAG_ACTIVITY_SINGLE_TOP = 0x20000000;
    public static final int FLAG_ACTIVITY_NEW_TASK = 0x10000000;
    public static final int FLAG_ACTIVITY_MULTIPLE_TASK = 0x08000000;
    public static final int FLAG_ACTIVITY_CLEAR_TOP = 0x04000000;
    public static final int FLAG_ACTIVITY_FORWARD_RESULT = 0x02000000;
    public static final int FLAG_ACTIVITY_EXCLUDE_FROM_RECENTS = 0x00800000;
    public static final int FLAG_ACTIVITY_BROUGHT_TO_FRONT = 0x00400000;
    public static final int FLAG_ACTIVITY_RESET_TASK_IF_NEEDED = 0x00200000;
    public static final int FLAG_ACTIVITY_NEW_DOCUMENT = 0x00080000;
    public static final int FLAG_ACTIVITY_NO_USER_ACTION = 0x00040000;
    public static final int FLAG_ACTIVITY_REORDER_TO_FRONT = 0x00020000;
    public static final int FLAG_ACTIVITY_NO_ANIMATION = 0x00010000;
    public static final int FLAG_ACTIVITY_CLEAR_TASK = 0x00008000;
    public static final int FLAG_RECEIVER_REGISTERED_ONLY = 0x40000000;
    public static final int FLAG_INCLUDE_STOPPED_PACKAGES = 0x00000020;

    public static final class ShortcutIconResource {
        public String packageName;
        public String resourceName;
    }

    public static final int FILL_IN_ACTION = 1;
    public static final int FILL_IN_CATEGORIES = 4;
    public static final int FILL_IN_CLIP_DATA = 128;
    public static final int FILL_IN_COMPONENT = 8;
    public static final int FILL_IN_DATA = 2;
    public static final int FILL_IN_IDENTIFIER = 256;
    public static final int FILL_IN_PACKAGE = 16;
    public static final int FILL_IN_SELECTOR = 64;
    public static final int FILL_IN_SOURCE_BOUNDS = 32;
    private String action;
    private Uri data;
    private String type;
    private String owner;
    private ComponentName component;
    private int flags;
    private Set<String> categories;
    private Bundle extras;
    private Intent selector;
    private ClipData clip;

    public Intent() {
    }

    public Intent(Intent other) {
        action = other.action;
        data = other.data;
        type = other.type;
        owner = other.owner;
        component = other.component;
        flags = other.flags;
        categories = other.categories == null ? null : new LinkedHashSet<>(other.categories);
        extras = other.extras == null ? null : new Bundle(other.extras);
        selector = other.selector;
        clip = other.clip;
    }

    public Intent(String action) {
        this.action = action;
    }

    public Intent(String action, Uri data) {
        this.action = action;
        this.data = data;
    }

    public Intent(Context context, Class<?> kind) {
        component = new ComponentName(context, kind);
    }

    public Intent(String action, Uri data, Context context, Class<?> kind) {
        this(action, data);
        component = new ComponentName(context, kind);
    }

    public static Intent createChooser(Intent target, CharSequence title) {
        Intent intent = new Intent(ACTION_CHOOSER);
        intent.putExtra(EXTRA_INTENT, target);
        if (title != null) {
            intent.putExtra(EXTRA_TITLE, title);
        }
        return intent;
    }

    public static Intent makeMainActivity(ComponentName activity) {
        Intent intent = new Intent(ACTION_MAIN);
        intent.setComponent(activity);
        intent.addCategory(CATEGORY_LAUNCHER);
        return intent;
    }

    public static Intent makeRestartActivityTask(ComponentName activity) {
        return makeMainActivity(activity).addFlags(FLAG_ACTIVITY_NEW_TASK | FLAG_ACTIVITY_CLEAR_TASK);
    }

    @Override
    public Object clone() {
        return new Intent(this);
    }

    public Intent cloneFilter() {
        Intent copy = new Intent(this);
        copy.extras = null;
        return copy;
    }

    public String getAction() {
        return action;
    }

    public Intent setAction(String action) {
        this.action = action;
        return this;
    }

    public Uri getData() {
        return data;
    }

    public String getDataString() {
        return data == null ? null : data.toString();
    }

    public String getScheme() {
        return data == null ? null : data.getScheme();
    }

    public Intent setData(Uri data) {
        this.data = data;
        type = null;
        return this;
    }

    public Intent setType(String type) {
        this.type = type;
        data = null;
        return this;
    }

    public Intent setDataAndType(Uri data, String type) {
        this.data = data;
        this.type = type;
        return this;
    }

    public String getType() {
        return type;
    }

    public String resolveType(Context context) {
        return type;
    }

    public String getPackage() {
        return owner;
    }

    public Intent setPackage(String owner) {
        this.owner = owner;
        return this;
    }

    public ComponentName getComponent() {
        return component;
    }

    public Intent setComponent(ComponentName component) {
        this.component = component;
        return this;
    }

    public Intent setClass(Context context, Class<?> kind) {
        return setComponent(new ComponentName(context, kind));
    }

    public Intent setClassName(Context context, String name) {
        return setComponent(new ComponentName(context, name));
    }

    public Intent setClassName(String owner, String name) {
        return setComponent(new ComponentName(owner, name));
    }

    public ComponentName resolveActivity(android.content.pm.PackageManager manager) {
        android.content.pm.ResolveInfo found = manager.resolveActivity(this, 0);
        return found == null ? null : new ComponentName(found.activityInfo.packageName, found.activityInfo.name);
    }

    public Intent getSelector() {
        return selector;
    }

    public void setSelector(Intent selector) {
        this.selector = selector;
    }

    public ClipData getClipData() {
        return clip;
    }

    public void setClipData(ClipData clip) {
        this.clip = clip;
    }

    public int getFlags() {
        return flags;
    }

    public Intent setFlags(int flags) {
        this.flags = flags;
        return this;
    }

    public Intent addFlags(int flags) {
        this.flags |= flags;
        return this;
    }

    public void removeFlags(int flags) {
        this.flags &= ~flags;
    }

    public Set<String> getCategories() {
        return categories;
    }

    public boolean hasCategory(String category) {
        return categories != null && categories.contains(category);
    }

    public Intent addCategory(String category) {
        if (categories == null) {
            categories = new LinkedHashSet<>();
        }
        categories.add(category);
        return this;
    }

    public void removeCategory(String category) {
        if (categories != null) {
            categories.remove(category);
            if (categories.isEmpty()) {
                categories = null;
            }
        }
    }

    public boolean filterEquals(Intent other) {
        return other != null && java.util.Objects.equals(action, other.action) && java.util.Objects.equals(data,
                other.data) && java.util.Objects.equals(type, other.type) && java.util.Objects.equals(owner,
                other.owner) && java.util.Objects.equals(component, other.component) && java.util.Objects.equals(
                categories, other.categories);
    }

    public int filterHashCode() {
        return java.util.Objects.hash(action, data, type, owner, component);
    }

    // Extras.

    /** Takes what is missing from another intent. */
    public int fillIn(Intent other, int flags) {
        int changes = 0;
        if (other.action != null && (action == null || (flags & FILL_IN_ACTION) != 0)) {
            action = other.action;
            changes |= FILL_IN_ACTION;
        }
        if ((other.data != null || other.type != null) && (data == null && type == null || (flags & FILL_IN_DATA)
                != 0)) {
            data = other.data;
            type = other.type;
            changes |= FILL_IN_DATA;
        }
        if (other.categories != null && (categories == null || (flags & FILL_IN_CATEGORIES) != 0)) {
            categories = new java.util.HashSet<>(other.categories);
            changes |= FILL_IN_CATEGORIES;
        }
        if (other.owner != null && (owner == null || (flags & FILL_IN_PACKAGE) != 0)) {
            owner = other.owner;
            changes |= FILL_IN_PACKAGE;
        }
        if (other.component != null && (flags & FILL_IN_COMPONENT) != 0) {
            component = other.component;
            changes |= FILL_IN_COMPONENT;
        }
        if (other.clip != null && (clip == null || (flags & FILL_IN_CLIP_DATA) != 0)) {
            clip = other.clip;
            changes |= FILL_IN_CLIP_DATA;
        }
        this.flags |= other.flags;
        if (other.extras != null) {
            Bundle both = new Bundle(other.extras);
            if (extras != null) {
                both.putAll(extras);
            }
            extras = both;
        }
        return changes;
    }

    private Bundle extras() {
        if (extras == null) {
            extras = new Bundle();
        }
        return extras;
    }

    private Bundle known() {
        return extras == null ? Bundle.EMPTY : extras;
    }

    public Bundle getExtras() {
        return extras == null ? null : new Bundle(extras);
    }

    public void setExtrasClassLoader(ClassLoader loader) {
    }

    public boolean hasExtra(String name) {
        return known().containsKey(name);
    }

    public void removeExtra(String name) {
        known().remove(name);
    }

    public Intent putExtras(Bundle other) {
        extras().putAll(other);
        return this;
    }

    public Intent putExtras(Intent other) {
        return other.extras == null ? this : putExtras(other.extras);
    }

    public Intent replaceExtras(Bundle other) {
        extras = other == null ? null : new Bundle(other);
        return this;
    }

    public Intent putExtra(String name, boolean value) {
        extras().putBoolean(name, value);
        return this;
    }

    public Intent putExtra(String name, byte value) {
        extras().putByte(name, value);
        return this;
    }

    public Intent putExtra(String name, char value) {
        extras().putChar(name, value);
        return this;
    }

    public Intent putExtra(String name, short value) {
        extras().putShort(name, value);
        return this;
    }

    public Intent putExtra(String name, int value) {
        extras().putInt(name, value);
        return this;
    }

    public Intent putExtra(String name, long value) {
        extras().putLong(name, value);
        return this;
    }

    public Intent putExtra(String name, float value) {
        extras().putFloat(name, value);
        return this;
    }

    public Intent putExtra(String name, double value) {
        extras().putDouble(name, value);
        return this;
    }

    public Intent putExtra(String name, String value) {
        extras().putString(name, value);
        return this;
    }

    public Intent putExtra(String name, CharSequence value) {
        extras().putCharSequence(name, value);
        return this;
    }

    public Intent putExtra(String name, Parcelable value) {
        extras().putParcelable(name, value);
        return this;
    }

    public Intent putExtra(String name, Parcelable[] value) {
        extras().putParcelableArray(name, value);
        return this;
    }

    public Intent putExtra(String name, Serializable value) {
        extras().putSerializable(name, value);
        return this;
    }

    public Intent putExtra(String name, boolean[] value) {
        extras().putBooleanArray(name, value);
        return this;
    }

    public Intent putExtra(String name, byte[] value) {
        extras().putByteArray(name, value);
        return this;
    }

    public Intent putExtra(String name, int[] value) {
        extras().putIntArray(name, value);
        return this;
    }

    public Intent putExtra(String name, long[] value) {
        extras().putLongArray(name, value);
        return this;
    }

    public Intent putExtra(String name, float[] value) {
        extras().putFloatArray(name, value);
        return this;
    }

    public Intent putExtra(String name, String[] value) {
        extras().putStringArray(name, value);
        return this;
    }

    public Intent putExtra(String name, Bundle value) {
        extras().putBundle(name, value);
        return this;
    }

    public Intent putStringArrayListExtra(String name, ArrayList<String> value) {
        extras().putStringArrayList(name, value);
        return this;
    }

    public Intent putIntegerArrayListExtra(String name, ArrayList<Integer> value) {
        extras().putIntegerArrayList(name, value);
        return this;
    }

    public Intent putParcelableArrayListExtra(String name, ArrayList<? extends Parcelable> value) {
        extras().putParcelableArrayList(name, value);
        return this;
    }

    public boolean getBooleanExtra(String name, boolean fallback) {
        return known().getBoolean(name, fallback);
    }

    public byte getByteExtra(String name, byte fallback) {
        return hasExtra(name) ? known().getByte(name) : fallback;
    }

    public char getCharExtra(String name, char fallback) {
        return hasExtra(name) ? known().getChar(name) : fallback;
    }

    public short getShortExtra(String name, short fallback) {
        return hasExtra(name) ? known().getShort(name) : fallback;
    }

    public int getIntExtra(String name, int fallback) {
        return known().getInt(name, fallback);
    }

    public long getLongExtra(String name, long fallback) {
        return known().getLong(name, fallback);
    }

    public float getFloatExtra(String name, float fallback) {
        return known().getFloat(name, fallback);
    }

    public double getDoubleExtra(String name, double fallback) {
        return known().getDouble(name, fallback);
    }

    public String getStringExtra(String name) {
        return known().getString(name);
    }

    public CharSequence getCharSequenceExtra(String name) {
        return known().getCharSequence(name);
    }

    public <T extends Parcelable> T getParcelableExtra(String name) {
        return known().getParcelable(name);
    }

    public <T> T getParcelableExtra(String name, Class<T> kind) {
        return known().getParcelable(name, kind);
    }

    public Parcelable[] getParcelableArrayExtra(String name) {
        return known().getParcelableArray(name);
    }

    public Serializable getSerializableExtra(String name) {
        return known().getSerializable(name);
    }

    public <T extends Serializable> T getSerializableExtra(String name, Class<T> kind) {
        return known().getSerializable(name, kind);
    }

    public boolean[] getBooleanArrayExtra(String name) {
        return known().getBooleanArray(name);
    }

    public byte[] getByteArrayExtra(String name) {
        return known().getByteArray(name);
    }

    public int[] getIntArrayExtra(String name) {
        return known().getIntArray(name);
    }

    public long[] getLongArrayExtra(String name) {
        return known().getLongArray(name);
    }

    public float[] getFloatArrayExtra(String name) {
        return known().getFloatArray(name);
    }

    public String[] getStringArrayExtra(String name) {
        return known().getStringArray(name);
    }

    public ArrayList<String> getStringArrayListExtra(String name) {
        return known().getStringArrayList(name);
    }

    public ArrayList<Integer> getIntegerArrayListExtra(String name) {
        return known().getIntegerArrayList(name);
    }

    public <T extends Parcelable> ArrayList<T> getParcelableArrayListExtra(String name) {
        return known().getParcelableArrayList(name);
    }

    public <T> ArrayList<T> getParcelableArrayListExtra(String name, Class<? extends T> kind) {
        return known().getParcelableArrayList(name, kind);
    }

    public Bundle getBundleExtra(String name) {
        return known().getBundle(name);
    }

    @Override
    public String toString() {
        StringBuilder text = new StringBuilder("Intent {");
        if (action != null) {
            text.append(" act=").append(action);
        }
        if (categories != null) {
            text.append(" cat=").append(categories);
        }
        if (data != null) {
            text.append(" dat=").append(data);
        }
        if (type != null) {
            text.append(" typ=").append(type);
        }
        if (component != null) {
            text.append(" cmp=").append(component.flattenToShortString());
        }
        return text.append(" }").toString();
    }

    @Override
    public int describeContents() {
        return 0;
    }

    @Override
    public void writeToParcel(android.os.Parcel parcel, int flags) {
        parcel.writeValue(new Intent(this));
    }
}

package android.content;

import android.net.Uri;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Iterator;
import java.util.List;

public class IntentFilter implements android.os.Parcelable {
    public static final int MATCH_CATEGORY_EMPTY = 0x0100000;
    public static final int NO_MATCH_TYPE = -1;
    public static final int NO_MATCH_DATA = -2;
    public static final int NO_MATCH_ACTION = -3;
    public static final int NO_MATCH_CATEGORY = -4;
    public static final int SYSTEM_HIGH_PRIORITY = 1000;
    public static final int SYSTEM_LOW_PRIORITY = -1000;

    public static class MalformedMimeTypeException extends android.util.AndroidException {
        public MalformedMimeTypeException() {
        }

        public MalformedMimeTypeException(String name) {
            super(name);
        }
    }

    private final List<String> actions = new ArrayList<>();
    private final List<String> categories = new ArrayList<>();
    private final List<String> schemes = new ArrayList<>();
    private final List<String> types = new ArrayList<>();
    private final List<String> hosts = new ArrayList<>();
    private int priority;

    public IntentFilter() {
    }

    public IntentFilter(String action) {
        addAction(action);
    }

    public IntentFilter(String action, String type) throws MalformedMimeTypeException {
        addAction(action);
        addDataType(type);
    }

    public IntentFilter(IntentFilter other) {
        actions.addAll(other.actions);
        categories.addAll(other.categories);
        schemes.addAll(other.schemes);
        types.addAll(other.types);
        hosts.addAll(other.hosts);
        priority = other.priority;
    }

    public final void setPriority(int priority) {
        this.priority = priority;
    }

    public final int getPriority() {
        return priority;
    }

    public final void addAction(String action) {
        actions.add(action);
    }

    public final int countActions() {
        return actions.size();
    }

    public final String getAction(int index) {
        return actions.get(index);
    }

    public final boolean hasAction(String action) {
        return actions.contains(action);
    }

    public final Iterator<String> actionsIterator() {
        return actions.iterator();
    }

    public final void addCategory(String category) {
        categories.add(category);
    }

    public final int countCategories() {
        return categories.size();
    }

    public final String getCategory(int index) {
        return categories.get(index);
    }

    public final boolean hasCategory(String category) {
        return categories.contains(category);
    }

    public final void addDataScheme(String scheme) {
        schemes.add(scheme);
    }

    public final boolean hasDataScheme(String scheme) {
        return schemes.contains(scheme);
    }

    public final int countDataSchemes() {
        return schemes.size();
    }

    public final String getDataScheme(int index) {
        return schemes.get(index);
    }

    public final void addDataAuthority(String host, String port) {
        hosts.add(host);
    }

    public final void addDataPath(String path, int kind) {
    }

    public final void addDataType(String type) throws MalformedMimeTypeException {
        if (type.indexOf('/') <= 0) {
            throw new MalformedMimeTypeException(type);
        }
        types.add(type);
    }

    /** The same without a check, for manifests. */
    public final void addType(String type) {
        types.add(type);
    }

    public final int countDataTypes() {
        return types.size();
    }

    private static boolean fits(String type, String wanted) {
        return wanted.equals("*/*") || wanted.equals("*") || type.equals("*/*") || wanted.equals(type)
                || wanted.endsWith("/*") && type.startsWith(wanted.substring(0, wanted.length() - 1))
                || type.endsWith("/*") && wanted.startsWith(type.substring(0, type.length() - 1));
    }

    private boolean fitsHost(Uri data) {
        String host = data == null ? null : data.getHost();
        for (String wanted : hosts) {
            if (wanted.equals("*") || wanted.equalsIgnoreCase(host) || wanted.startsWith("*") && host != null
                    && host.endsWith(wanted.substring(1))) {
                return true;
            }
        }
        return hosts.isEmpty() || schemes.isEmpty();
    }

    public final int match(String action, String type, String scheme, Uri data, Collection<String> categories,
            String tag) {
        if (action != null && !actions.contains(action)) {
            return NO_MATCH_ACTION;
        }
        if (type == null ? !types.isEmpty() : types.isEmpty()) {
            return NO_MATCH_TYPE;
        }
        if (type != null) {
            boolean isRight = false;
            for (String wanted : types) {
                isRight |= fits(type, wanted);
            }
            if (!isRight) {
                return NO_MATCH_TYPE;
            }
        }
        boolean isUsual = scheme == null || type != null && (scheme.equals("content") || scheme.equals("file"));
        if (schemes.isEmpty() ? !isUsual : !schemes.contains(scheme) || !fitsHost(data)) {
            return NO_MATCH_DATA;
        }
        if (categories != null) {
            for (String category : categories) {
                if (!this.categories.contains(category)) {
                    return NO_MATCH_CATEGORY;
                }
            }
        }
        return MATCH_CATEGORY_EMPTY;
    }

    public final int match(ContentResolver resolver, Intent intent, boolean resolves, String tag) {
        return match(intent.getAction(), intent.getType(), intent.getScheme(), intent.getData(),
                intent.getCategories(), tag);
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

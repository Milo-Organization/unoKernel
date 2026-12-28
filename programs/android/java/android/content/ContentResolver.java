package android.content;

import android.database.ContentObserver;
import android.database.Cursor;
import android.net.Uri;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

public class ContentResolver {
    public static final String SCHEME_CONTENT = "content";
    public static final String SCHEME_FILE = "file";
    public static final String SCHEME_ANDROID_RESOURCE = "android.resource";
    public static final String CURSOR_ITEM_BASE_TYPE = "vnd.android.cursor.item";
    public static final String CURSOR_DIR_BASE_TYPE = "vnd.android.cursor.dir";

    private final Context context;
    private final Map<String, ContentProvider> providers = new HashMap<>();
    private final Map<ContentObserver, Uri> observers = new HashMap<>();

    public ContentResolver(Context context) {
        this.context = context;
    }

    /** Lets a part of the app answer for some names. */
    public final void add(String names, ContentProvider provider) {
        for (String name : names.split(";")) {
            providers.put(name, provider);
        }
    }

    private ContentProvider provider(Uri uri) {
        return providers.get(uri.getAuthority());
    }

    public final Cursor query(Uri uri, String[] columns, String where, String[] values, String order) {
        ContentProvider provider = provider(uri);
        return provider == null ? null : provider.query(uri, columns, where, values, order);
    }

    public final String getType(Uri uri) {
        ContentProvider provider = provider(uri);
        return provider == null ? null : provider.getType(uri);
    }

    private static IllegalArgumentException unknown(Uri uri) {
        return new IllegalArgumentException("Unknown URL " + uri);
    }

    public final Uri insert(Uri uri, ContentValues values) {
        ContentProvider provider = provider(uri);
        if (provider == null) {
            throw unknown(uri);
        }
        return provider.insert(uri, values);
    }

    public final int delete(Uri uri, String where, String[] values) {
        ContentProvider provider = provider(uri);
        if (provider == null) {
            throw unknown(uri);
        }
        return provider.delete(uri, where, values);
    }

    public final int update(Uri uri, ContentValues content, String where, String[] values) {
        ContentProvider provider = provider(uri);
        if (provider == null) {
            throw unknown(uri);
        }
        return provider.update(uri, content, where, values);
    }

    public final InputStream openInputStream(Uri uri) throws FileNotFoundException {
        String scheme = uri.getScheme();
        if (SCHEME_FILE.equals(scheme) || scheme == null) {
            return new FileInputStream(new File(uri.getPath()));
        }
        if (SCHEME_ANDROID_RESOURCE.equals(scheme)) {
            List<String> path = uri.getPathSegments();
            int id = path.size() == 1 ? Integer.parseInt(path.get(0)) : context.getResources().getIdentifier(
                    path.get(1), path.get(0), uri.getAuthority());
            return context.getResources().openRawResource(id);
        }
        throw new FileNotFoundException("No content provider: " + uri);
    }

    public final OutputStream openOutputStream(Uri uri) throws FileNotFoundException {
        return openOutputStream(uri, "w");
    }

    public final OutputStream openOutputStream(Uri uri, String mode) throws FileNotFoundException {
        if (SCHEME_FILE.equals(uri.getScheme()) || uri.getScheme() == null) {
            return new FileOutputStream(new File(uri.getPath()), mode.contains("a"));
        }
        throw new FileNotFoundException("No content provider: " + uri);
    }

    public final void registerContentObserver(Uri uri, boolean withChildren, ContentObserver observer) {
        observers.put(observer, uri);
    }

    public final void unregisterContentObserver(ContentObserver observer) {
        observers.remove(observer);
    }

    public void notifyChange(Uri uri, ContentObserver from) {
        for (Map.Entry<ContentObserver, Uri> entry : new ArrayList<>(observers.entrySet())) {
            if (uri.toString().startsWith(entry.getValue().toString())) {
                entry.getKey().dispatchChange(false, uri);
            }
        }
    }

    public void notifyChange(Uri uri, ContentObserver from, int flags) {
        notifyChange(uri, from);
    }

    public void takePersistableUriPermission(Uri uri, int flags) {
    }

    public void releasePersistableUriPermission(Uri uri, int flags) {
    }
}

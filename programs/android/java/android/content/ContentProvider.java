package android.content;

import android.content.pm.ProviderInfo;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;

public abstract class ContentProvider implements ComponentCallbacks2 {
    private Context context;

    public void attachInfo(Context context, ProviderInfo info) {
        if (this.context == null) {
            this.context = context;
            onCreate();
        }
    }

    public final Context getContext() {
        return context;
    }

    public final Context requireContext() {
        return context;
    }

    public final String getCallingPackage() {
        return context.getPackageName();
    }

    public abstract boolean onCreate();

    public abstract Cursor query(Uri uri, String[] columns, String where, String[] values, String order);

    public abstract String getType(Uri uri);

    public abstract Uri insert(Uri uri, ContentValues values);

    public abstract int delete(Uri uri, String where, String[] values);

    public abstract int update(Uri uri, ContentValues content, String where, String[] values);

    public Bundle call(String method, String argument, Bundle extras) {
        return null;
    }

    @Override
    public void onConfigurationChanged(android.content.res.Configuration configuration) {
    }

    @Override
    public void onLowMemory() {
    }

    @Override
    public void onTrimMemory(int level) {
    }
}

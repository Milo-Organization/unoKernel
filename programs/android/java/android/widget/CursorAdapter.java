package android.widget;

import android.content.Context;
import android.content.res.Resources;
import android.database.ContentObserver;
import android.database.Cursor;
import android.database.DataSetObserver;
import android.os.Handler;
import android.view.ContextThemeWrapper;
import android.view.View;
import android.view.ViewGroup;

/** Shows the rows of a cursor. */
public abstract class CursorAdapter extends BaseAdapter implements Filterable, ThemedSpinnerAdapter {
    public static final int FLAG_AUTO_REQUERY = 1;
    public static final int FLAG_REGISTER_CONTENT_OBSERVER = 2;
    private Context context;
    private Context dropDownContext;
    private Cursor cursor;
    private int idColumn = -1;
    private ContentObserver watcher;
    private DataSetObserver observer;
    private FilterQueryProvider provider;
    private Filter filter;

    public CursorAdapter(Context context, Cursor cursor) {
        start(context, cursor, FLAG_AUTO_REQUERY);
    }

    public CursorAdapter(Context context, Cursor cursor, boolean asksAgain) {
        start(context, cursor, asksAgain ? FLAG_AUTO_REQUERY : FLAG_REGISTER_CONTENT_OBSERVER);
    }

    public CursorAdapter(Context context, Cursor cursor, int flags) {
        start(context, cursor, flags);
    }

    protected void init(Context context, Cursor cursor, boolean asksAgain) {
        start(context, cursor, asksAgain ? FLAG_AUTO_REQUERY : FLAG_REGISTER_CONTENT_OBSERVER);
    }

    private void start(Context context, Cursor cursor, int flags) {
        this.context = context;
        if (flags != 0) {
            watcher = new ContentObserver(new Handler()) {
                @Override
                public boolean deliverSelfNotifications() {
                    return true;
                }

                @Override
                public void onChange(boolean isSelf) {
                    onContentChanged();
                }
            };
            observer = new DataSetObserver() {
                @Override
                public void onChanged() {
                    notifyDataSetChanged();
                }

                @Override
                public void onInvalidated() {
                    notifyDataSetInvalidated();
                }
            };
        }
        take(cursor);
    }

    private void take(Cursor next) {
        cursor = next;
        idColumn = next == null ? -1 : next.getColumnIndexOrThrow("_id");
        if (next != null && watcher != null) {
            next.registerContentObserver(watcher);
            next.registerDataSetObserver(observer);
        }
    }

    public Cursor getCursor() {
        return cursor;
    }

    @Override
    public int getCount() {
        return cursor == null ? 0 : cursor.getCount();
    }

    @Override
    public Object getItem(int position) {
        if (cursor != null) {
            cursor.moveToPosition(position);
        }
        return cursor;
    }

    @Override
    public long getItemId(int position) {
        return cursor != null && cursor.moveToPosition(position) ? cursor.getLong(idColumn) : 0;
    }

    @Override
    public boolean hasStableIds() {
        return true;
    }

    private void go(int position) {
        if (cursor == null) {
            throw new IllegalStateException("this should only be called when the cursor is valid");
        }
        if (!cursor.moveToPosition(position)) {
            throw new IllegalStateException("couldn't move cursor to position " + position);
        }
    }

    @Override
    public View getView(int position, View old, ViewGroup parent) {
        go(position);
        View view = old == null ? newView(context, cursor, parent) : old;
        bindView(view, context, cursor);
        return view;
    }

    @Override
    public View getDropDownView(int position, View old, ViewGroup parent) {
        if (cursor == null) {
            return null;
        }
        Context used = dropDownContext == null ? context : dropDownContext;
        go(position);
        View view = old == null ? newDropDownView(used, cursor, parent) : old;
        bindView(view, used, cursor);
        return view;
    }

    @Override
    public void setDropDownViewTheme(Resources.Theme theme) {
        dropDownContext = theme == null ? null : new ContextThemeWrapper(context, theme);
    }

    @Override
    public Resources.Theme getDropDownViewTheme() {
        return dropDownContext == null ? null : dropDownContext.getTheme();
    }

    public abstract View newView(Context context, Cursor cursor, ViewGroup parent);

    public View newDropDownView(Context context, Cursor cursor, ViewGroup parent) {
        return newView(context, cursor, parent);
    }

    public abstract void bindView(View view, Context context, Cursor cursor);

    public void changeCursor(Cursor next) {
        Cursor old = swapCursor(next);
        if (old != null) {
            old.close();
        }
    }

    public Cursor swapCursor(Cursor next) {
        if (next == cursor) {
            return null;
        }
        Cursor old = cursor;
        if (old != null && watcher != null) {
            old.unregisterContentObserver(watcher);
            old.unregisterDataSetObserver(observer);
        }
        take(next);
        if (next == null) {
            notifyDataSetInvalidated();
        } else {
            notifyDataSetChanged();
        }
        return old;
    }

    public CharSequence convertToString(Cursor cursor) {
        return cursor == null ? "" : cursor.toString();
    }

    public Cursor runQueryOnBackgroundThread(CharSequence text) {
        return provider != null ? provider.runQuery(text) : cursor;
    }

    public FilterQueryProvider getFilterQueryProvider() {
        return provider;
    }

    public void setFilterQueryProvider(FilterQueryProvider provider) {
        this.provider = provider;
    }

    protected void onContentChanged() {
    }

    @Override
    public Filter getFilter() {
        if (filter == null) {
            filter = new Filter() {
                @Override
                public CharSequence convertResultToString(Object result) {
                    return convertToString((Cursor) result);
                }

                @Override
                protected FilterResults performFiltering(CharSequence text) {
                    FilterResults results = new FilterResults();
                    Cursor found = runQueryOnBackgroundThread(text);
                    results.values = found;
                    results.count = found == null ? 0 : found.getCount();
                    return results;
                }

                @Override
                protected void publishResults(CharSequence text, FilterResults results) {
                    if (results.values != null && results.values != cursor) {
                        changeCursor((Cursor) results.values);
                    }
                }
            };
        }
        return filter;
    }
}

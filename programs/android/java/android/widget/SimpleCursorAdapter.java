package android.widget;

import android.content.Context;
import android.database.Cursor;
import android.net.Uri;
import android.view.View;

/** Shows the columns of a cursor: each one belongs to one view of the layout. */
public class SimpleCursorAdapter extends ResourceCursorAdapter {
    public interface ViewBinder {
        boolean setViewValue(View view, Cursor cursor, int column);
    }

    public interface CursorToStringConverter {
        CharSequence convertToString(Cursor cursor);
    }

    private String[] names;
    private int[] columns;
    private int[] views;
    private ViewBinder binder;
    private CursorToStringConverter converter;
    private int textColumn = -1;

    public SimpleCursorAdapter(Context context, int layout, Cursor cursor, String[] names, int[] views) {
        super(context, layout, cursor);
        this.names = names;
        this.views = views;
        findColumns(cursor);
    }

    public SimpleCursorAdapter(Context context, int layout, Cursor cursor, String[] names, int[] views,
            int flags) {
        super(context, layout, cursor, flags);
        this.names = names;
        this.views = views;
        findColumns(cursor);
    }

    private void findColumns(Cursor cursor) {
        columns = null;
        if (cursor != null) {
            columns = new int[names.length];
            for (int i = 0; i < names.length; i++) {
                columns[i] = cursor.getColumnIndexOrThrow(names[i]);
            }
        }
    }

    @Override
    public void bindView(View row, Context context, Cursor cursor) {
        for (int i = 0; i < views.length; i++) {
            View view = row.findViewById(views[i]);
            if (view == null || binder != null && binder.setViewValue(view, cursor, columns[i])) {
                continue;
            }
            String text = cursor.getString(columns[i]);
            text = text == null ? "" : text;
            if (view instanceof TextView) {
                setViewText((TextView) view, text);
            } else if (view instanceof ImageView) {
                setViewImage((ImageView) view, text);
            } else {
                throw new IllegalStateException(view.getClass().getName()
                        + " is not a view that can be bounds by this SimpleCursorAdapter");
            }
        }
    }

    public ViewBinder getViewBinder() {
        return binder;
    }

    public void setViewBinder(ViewBinder binder) {
        this.binder = binder;
    }

    public void setViewImage(ImageView view, String text) {
        try {
            view.setImageResource(Integer.parseInt(text));
        } catch (NumberFormatException error) {
            view.setImageURI(Uri.parse(text));
        }
    }

    public void setViewText(TextView view, String text) {
        view.setText(text);
    }

    public int getStringConversionColumn() {
        return textColumn;
    }

    public void setStringConversionColumn(int column) {
        textColumn = column;
    }

    public CursorToStringConverter getCursorToStringConverter() {
        return converter;
    }

    public void setCursorToStringConverter(CursorToStringConverter converter) {
        this.converter = converter;
    }

    @Override
    public CharSequence convertToString(Cursor cursor) {
        return converter != null ? converter.convertToString(cursor) : textColumn >= 0 ? cursor.getString(textColumn)
                : super.convertToString(cursor);
    }

    @Override
    public Cursor swapCursor(Cursor next) {
        findColumns(next);
        return super.swapCursor(next);
    }

    public void changeCursorAndColumns(Cursor next, String[] names, int[] views) {
        this.names = names;
        this.views = views;
        super.changeCursor(next);
        findColumns(next);
        notifyDataSetChanged();
    }
}

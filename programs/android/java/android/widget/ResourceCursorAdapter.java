package android.widget;

import android.content.Context;
import android.database.Cursor;
import android.view.LayoutInflater;
import android.view.View;
import android.view.ViewGroup;

public abstract class ResourceCursorAdapter extends CursorAdapter {
    private int layout;
    private int dropDown;

    public ResourceCursorAdapter(Context context, int layout, Cursor cursor) {
        super(context, cursor);
        setViewResource(layout);
        dropDown = layout;
    }

    public ResourceCursorAdapter(Context context, int layout, Cursor cursor, boolean asksAgain) {
        super(context, cursor, asksAgain);
        setViewResource(layout);
        dropDown = layout;
    }

    public ResourceCursorAdapter(Context context, int layout, Cursor cursor, int flags) {
        super(context, cursor, flags);
        setViewResource(layout);
        dropDown = layout;
    }

    @Override
    public View newView(Context context, Cursor cursor, ViewGroup parent) {
        return LayoutInflater.from(context).inflate(layout, parent, false);
    }

    @Override
    public View newDropDownView(Context context, Cursor cursor, ViewGroup parent) {
        return LayoutInflater.from(context).inflate(dropDown, parent, false);
    }

    public void setViewResource(int layout) {
        this.layout = layout;
    }

    public void setDropDownViewResource(int layout) {
        dropDown = layout;
    }
}

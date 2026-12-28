package android.database;

import android.net.Uri;
import android.os.Bundle;

public abstract class AbstractCursor implements Cursor {
    protected int mPos = -1;
    protected boolean mClosed;
    private final DataSetObservable observers = new DataSetObservable();
    private Uri uri;

    @Override
    public abstract int getCount();

    @Override
    public abstract String[] getColumnNames();

    public boolean onMove(int from, int to) {
        return true;
    }

    @Override
    public final int getPosition() {
        return mPos;
    }

    @Override
    public final boolean moveToPosition(int position) {
        int count = getCount();
        if (position >= count) {
            mPos = count;
            return false;
        }
        if (position < 0) {
            mPos = -1;
            return false;
        }
        if (position != mPos && !onMove(mPos, position)) {
            mPos = -1;
            return false;
        }
        mPos = position;
        return true;
    }

    @Override
    public final boolean move(int distance) {
        return moveToPosition(mPos + distance);
    }

    @Override
    public final boolean moveToFirst() {
        return moveToPosition(0);
    }

    @Override
    public final boolean moveToLast() {
        return moveToPosition(getCount() - 1);
    }

    @Override
    public final boolean moveToNext() {
        return moveToPosition(mPos + 1);
    }

    @Override
    public final boolean moveToPrevious() {
        return moveToPosition(mPos - 1);
    }

    @Override
    public final boolean isFirst() {
        return mPos == 0 && getCount() != 0;
    }

    @Override
    public final boolean isLast() {
        int count = getCount();
        return count != 0 && mPos == count - 1;
    }

    @Override
    public final boolean isBeforeFirst() {
        return getCount() == 0 || mPos == -1;
    }

    @Override
    public final boolean isAfterLast() {
        return getCount() == 0 || mPos == getCount();
    }

    @Override
    public int getColumnCount() {
        return getColumnNames().length;
    }

    @Override
    public int getColumnIndex(String name) {
        String[] names = getColumnNames();
        for (int i = 0; i < names.length; i++) {
            if (names[i].equalsIgnoreCase(name)) {
                return i;
            }
        }
        return -1;
    }

    @Override
    public int getColumnIndexOrThrow(String name) {
        int index = getColumnIndex(name);
        if (index < 0) {
            throw new IllegalArgumentException("column '" + name + "' does not exist");
        }
        return index;
    }

    @Override
    public String getColumnName(int column) {
        return getColumnNames()[column];
    }

    @Override
    public byte[] getBlob(int column) {
        throw new UnsupportedOperationException("getBlob is not supported");
    }

    @Override
    public int getType(int column) {
        return FIELD_TYPE_STRING;
    }

    protected void checkPosition() {
        if (mPos < 0 || mPos >= getCount()) {
            throw new CursorIndexOutOfBoundsException(mPos, getCount());
        }
    }

    @Override
    public void deactivate() {
    }

    @Override
    public boolean requery() {
        observers.notifyChanged();
        return true;
    }

    @Override
    public void close() {
        mClosed = true;
    }

    @Override
    public boolean isClosed() {
        return mClosed;
    }

    @Override
    public void registerContentObserver(ContentObserver observer) {
    }

    @Override
    public void unregisterContentObserver(ContentObserver observer) {
    }

    @Override
    public void registerDataSetObserver(DataSetObserver observer) {
        observers.registerObserver(observer);
    }

    @Override
    public void unregisterDataSetObserver(DataSetObserver observer) {
        observers.unregisterObserver(observer);
    }

    @Override
    public void setNotificationUri(android.content.ContentResolver resolver, Uri uri) {
        this.uri = uri;
    }

    @Override
    public Uri getNotificationUri() {
        return uri;
    }

    @Override
    public boolean getWantsAllOnMoveCalls() {
        return false;
    }

    @Override
    public Bundle getExtras() {
        return Bundle.EMPTY;
    }

    @Override
    public Bundle respond(Bundle extras) {
        return Bundle.EMPTY;
    }
}

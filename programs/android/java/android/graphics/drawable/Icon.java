package android.graphics.drawable;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.PorterDuff;
import android.net.Uri;

public final class Icon implements android.os.Parcelable {
    public static final int TYPE_BITMAP = 1;
    public static final int TYPE_RESOURCE = 2;
    public static final int TYPE_DATA = 3;
    public static final int TYPE_URI = 4;
    public static final int TYPE_ADAPTIVE_BITMAP = 5;
    public static final int TYPE_URI_ADAPTIVE_BITMAP = 6;

    private final int type;
    private Bitmap bitmap;
    private int id;
    private String owner;
    private Uri uri;
    private ColorStateList tint;
    private PorterDuff.Mode tintMode;

    private Icon(int type) {
        this.type = type;
    }

    public static Icon createWithResource(Context context, int id) {
        return createWithResource(context.getPackageName(), id);
    }

    public static Icon createWithResource(String owner, int id) {
        Icon icon = new Icon(TYPE_RESOURCE);
        icon.id = id;
        icon.owner = owner;
        return icon;
    }

    public static Icon createWithBitmap(Bitmap bitmap) {
        Icon icon = new Icon(TYPE_BITMAP);
        icon.bitmap = bitmap;
        return icon;
    }

    public static Icon createWithAdaptiveBitmap(Bitmap bitmap) {
        Icon icon = new Icon(TYPE_ADAPTIVE_BITMAP);
        icon.bitmap = bitmap;
        return icon;
    }

    public static Icon createWithData(byte[] data, int start, int count) {
        Icon icon = new Icon(TYPE_DATA);
        icon.bitmap = BitmapFactory.decodeByteArray(data, start, count);
        return icon;
    }

    public static Icon createWithContentUri(Uri uri) {
        Icon icon = new Icon(TYPE_URI);
        icon.uri = uri;
        return icon;
    }

    public static Icon createWithContentUri(String uri) {
        return createWithContentUri(Uri.parse(uri));
    }

    public static Icon createWithFilePath(String path) {
        return createWithContentUri(Uri.fromFile(new java.io.File(path)));
    }

    public int getType() {
        return type;
    }

    public int getResId() {
        return id;
    }

    public String getResPackage() {
        return owner;
    }

    public Uri getUri() {
        return uri;
    }

    public Icon setTint(int color) {
        return setTintList(ColorStateList.valueOf(color));
    }

    public Icon setTintList(ColorStateList colors) {
        tint = colors;
        return this;
    }

    public Icon setTintMode(PorterDuff.Mode mode) {
        tintMode = mode;
        return this;
    }

    public Drawable loadDrawable(Context context) {
        Drawable result;
        if (type == TYPE_RESOURCE) {
            result = context.getDrawable(id);
        } else if (type == TYPE_URI) {
            result = Drawable.createFromPath(uri.getPath());
        } else {
            result = new BitmapDrawable(context.getResources(), bitmap);
            if (type == TYPE_ADAPTIVE_BITMAP) {
                result = new AdaptiveIconDrawable(null, result);
            }
        }
        if (result != null && tint != null) {
            result.setTintList(tint);
            result.setTintMode(tintMode);
        }
        return result;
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

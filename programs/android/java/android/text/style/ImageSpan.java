package android.text.style;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.drawable.BitmapDrawable;
import android.graphics.drawable.Drawable;

public class ImageSpan extends DynamicDrawableSpan {
    private final Drawable picture;
    private final String source;

    private ImageSpan(Drawable picture, String source, int alignment, boolean needsSize) {
        super(alignment);
        this.picture = picture;
        this.source = source;
        if (needsSize) {
            picture.setBounds(0, 0, picture.getIntrinsicWidth(), picture.getIntrinsicHeight());
        }
    }

    public ImageSpan(Drawable picture) {
        this(picture, null, ALIGN_BOTTOM, false);
    }

    public ImageSpan(Drawable picture, int alignment) {
        this(picture, null, alignment, false);
    }

    public ImageSpan(Drawable picture, String source) {
        this(picture, source, ALIGN_BOTTOM, false);
    }

    public ImageSpan(Context context, Bitmap bitmap) {
        this(context, bitmap, ALIGN_BOTTOM);
    }

    public ImageSpan(Context context, Bitmap bitmap, int alignment) {
        this(new BitmapDrawable(context.getResources(), bitmap), null, alignment, true);
    }

    public ImageSpan(Context context, int id) {
        this(context, id, ALIGN_BOTTOM);
    }

    public ImageSpan(Context context, int id, int alignment) {
        this(context.getDrawable(id), null, alignment, true);
    }

    @Override
    public Drawable getDrawable() {
        return picture;
    }

    public String getSource() {
        return source;
    }
}

package uno;

import android.content.res.Resources;
import android.content.res.TypedArray;
import android.graphics.LinearGradient;
import android.graphics.RadialGradient;
import android.graphics.Shader;
import android.graphics.SweepGradient;
import android.util.AttributeSet;
import android.util.TypedValue;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

/** Reads a gradient that is in a file of its own. */
public final class Gradient {
    private Gradient() {
    }

    /** The gradient that a value names, or null if it is something else. */
    public static Shader read(Resources resources, TypedValue value, Resources.Theme theme) {
        if (value == null || value.string == null || !value.string.toString().endsWith(".xml")) {
            return null;
        }
        XmlFile file = XmlFile.open(value.assetCookie, value.string.toString());
        try {
            int event = file == null ? XmlPullParser.END_DOCUMENT : file.getEventType();
            while (event != XmlPullParser.START_TAG && event != XmlPullParser.END_DOCUMENT) {
                event = file.next();
            }
            return event != XmlPullParser.START_TAG || !file.getName().equals("gradient") ? null : read(resources,
                    file, theme);
        } catch (XmlPullParserException | IOException error) {
            return null;
        }
    }

    private static Shader read(Resources resources, XmlFile file, Resources.Theme theme) throws IOException,
            XmlPullParserException {
        TypedArray values = resources.obtain(theme, (AttributeSet) file, new int[] {android.R.attr.type,
            android.R.attr.startX, android.R.attr.startY, android.R.attr.endX, android.R.attr.endY,
            android.R.attr.centerX, android.R.attr.centerY, android.R.attr.gradientRadius,
            android.R.attr.startColor, android.R.attr.centerColor, android.R.attr.endColor,
            android.R.attr.tileMode});
        int type = values.getInt(0, 0);
        float[] v = new float[8];
        for (int i = 1; i < 8; i++) {
            v[i] = values.getFloat(i, 0);
        }
        List<Integer> colors = new ArrayList<>();
        List<Float> places = new ArrayList<>();
        int start = values.getColor(8, 0);
        int center = values.getColor(9, 0);
        int end = values.getColor(10, 0);
        boolean hasCenter = values.hasValue(9);
        int tile = values.getInt(11, 0);
        values.recycle();
        int depth = file.getDepth();
        for (int event = file.next(); event != XmlPullParser.END_DOCUMENT && !(event == XmlPullParser.END_TAG
                && file.getDepth() <= depth); event = file.next()) {
            if (event == XmlPullParser.START_TAG && file.getName().equals("item")) {
                TypedArray item = resources.obtain(theme, file, new int[] {android.R.attr.color,
                    android.R.attr.offset});
                colors.add(item.getColor(0, 0));
                places.add(item.getFloat(1, 0));
                item.recycle();
            }
        }
        if (colors.size() < 2) {
            colors.clear();
            places.clear();
            colors.add(start);
            places.add(0f);
            if (hasCenter) {
                colors.add(center);
                places.add(0.5f);
            }
            colors.add(end);
            places.add(1f);
        }
        int[] all = new int[colors.size()];
        float[] at = new float[all.length];
        for (int i = 0; i < all.length; i++) {
            all[i] = colors.get(i);
            at[i] = places.get(i);
        }
        Shader.TileMode mode = Shader.TileMode.values()[Math.max(0, tile)];
        return type == 1 ? new RadialGradient(v[5], v[6], Math.max(0.001f, v[7]), all, at, mode) : type == 2
                ? new SweepGradient(v[5], v[6], all, at) : new LinearGradient(v[1], v[2], v[3], v[4], all, at, mode);
    }
}

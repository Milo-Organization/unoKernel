package android.content.res;

import android.graphics.Color;
import android.util.AttributeSet;
import android.util.StateSet;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

public class ColorStateList implements android.os.Parcelable {
    private static final int[] ATTRIBUTES = {android.R.attr.color, android.R.attr.alpha};
    private final int[][] states;
    private final int[] colors;

    public ColorStateList(int[][] states, int[] colors) {
        this.states = states;
        this.colors = colors;
    }

    public static ColorStateList valueOf(int color) {
        return new ColorStateList(new int[][] {{}}, new int[] {color});
    }

    public static ColorStateList createFromXml(Resources resources, XmlPullParser parser) throws IOException,
            XmlPullParserException {
        return createFromXml(resources, parser, null);
    }

    public static ColorStateList createFromXml(Resources resources, XmlPullParser parser, Resources.Theme theme)
            throws IOException, XmlPullParserException {
        List<int[]> states = new ArrayList<>();
        List<Integer> colors = new ArrayList<>();
        AttributeSet attributes = android.util.Xml.asAttributeSet(parser);
        for (int event = parser.getEventType(); event != XmlPullParser.END_DOCUMENT; event = parser.next()) {
            if (event != XmlPullParser.START_TAG || !"item".equals(parser.getName())) {
                continue;
            }
            TypedArray values = resources.obtain(theme, attributes, ATTRIBUTES);
            int color = values.getColor(0, Color.MAGENTA);
            float alpha = values.getFloat(1, 1);
            values.recycle();
            if (alpha != 1) {
                color = color & 0xFFFFFF | Math.round(Color.alpha(color) * alpha) << 24;
            }
            states.add(states(attributes));
            colors.add(color);
        }
        int[] all = new int[colors.size()];
        for (int i = 0; i < all.length; i++) {
            all[i] = colors.get(i);
        }
        return new ColorStateList(states.toArray(new int[0][]), all);
    }

    /** The states that an item in a list is for. */
    public static int[] states(AttributeSet attributes) {
        int[] result = new int[attributes.getAttributeCount()];
        int count = 0;
        for (int i = 0; i < result.length; i++) {
            int name = attributes.getAttributeNameResource(i);
            String text = attributes.getAttributeName(i);
            if (name != 0 && text != null && text.startsWith("state_")) {
                result[count++] = attributes.getAttributeBooleanValue(i, false) ? name : -name;
            }
        }
        return StateSet.trimStateSet(result, count);
    }

    public ColorStateList withAlpha(int alpha) {
        int[] result = colors.clone();
        for (int i = 0; i < result.length; i++) {
            result[i] = result[i] & 0xFFFFFF | alpha << 24;
        }
        return new ColorStateList(states, result);
    }

    public boolean isStateful() {
        return states.length > 0 && states[0].length > 0;
    }

    public boolean isOpaque() {
        for (int color : colors) {
            if (Color.alpha(color) != 255) {
                return false;
            }
        }
        return true;
    }

    public int getColorForState(int[] state, int fallback) {
        for (int i = 0; i < states.length; i++) {
            if (StateSet.stateSetMatches(states[i], state)) {
                return colors[i];
            }
        }
        return fallback;
    }

    public int getDefaultColor() {
        for (int i = 0; i < states.length; i++) {
            if (states[i].length == 0) {
                return colors[i];
            }
        }
        return colors.length > 0 ? colors[0] : Color.MAGENTA;
    }

    @Override
    public String toString() {
        return "ColorStateList{" + java.util.Arrays.toString(colors) + "}";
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

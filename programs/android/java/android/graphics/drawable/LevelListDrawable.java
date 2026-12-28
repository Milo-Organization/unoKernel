package android.graphics.drawable;

import android.content.res.Resources;
import android.content.res.TypedArray;
import android.util.AttributeSet;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

public class LevelListDrawable extends DrawableContainer {
    private List<int[]> levels = new ArrayList<>();

    public void addLevel(int low, int high, Drawable drawable) {
        if (drawable != null) {
            add(drawable);
            levels.add(new int[] {low, high});
            onLevelChange(getLevel());
        }
    }

    @Override
    protected boolean onLevelChange(int level) {
        int found = -1;
        for (int i = levels.size() - 1; i >= 0; i--) {
            if (level >= levels.get(i)[0] && level <= levels.get(i)[1]) {
                found = i;
            }
        }
        return selectDrawable(found) || super.onLevelChange(level);
    }

    @Override
    public void inflate(Resources resources, XmlPullParser parser, AttributeSet attributes, Resources.Theme theme)
            throws XmlPullParserException, IOException {
        super.inflate(resources, parser, attributes, theme);
        int depth = parser.getDepth();
        while (nextInside(parser, depth)) {
            TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.minLevel,
                android.R.attr.maxLevel, android.R.attr.drawable});
            int low = values.getInt(0, 0);
            int high = values.getInt(1, 0);
            Drawable drawable = values.getDrawable(2);
            values.recycle();
            addLevel(low, high, drawable == null ? inside(resources, parser, theme) : drawable);
        }
    }
}

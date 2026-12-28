package android.graphics.drawable;

import android.content.res.ColorStateList;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.util.AttributeSet;
import android.util.StateSet;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

public class StateListDrawable extends DrawableContainer {
    private List<int[]> sets = new ArrayList<>();

    public void addState(int[] states, Drawable drawable) {
        if (drawable != null) {
            add(drawable);
            sets.add(states);
            onStateChange(getState());
        }
    }

    @Override
    protected Drawable copy() {
        StateListDrawable copy = (StateListDrawable) super.copy();
        copy.sets = new ArrayList<>(sets);
        return copy;
    }

    @Override
    public boolean isStateful() {
        return true;
    }

    private int find(int[] states) {
        for (int i = 0; i < sets.size(); i++) {
            if (StateSet.stateSetMatches(sets.get(i), states)) {
                return i;
            }
        }
        return -1;
    }

    @Override
    protected boolean onStateChange(int[] states) {
        int index = find(states);
        boolean hasChanged = super.onStateChange(states);
        return selectDrawable(index < 0 ? find(StateSet.WILD_CARD) : index) || hasChanged;
    }

    @Override
    public void inflate(Resources resources, XmlPullParser parser, AttributeSet attributes, Resources.Theme theme)
            throws XmlPullParserException, IOException {
        super.inflate(resources, parser, attributes, theme);
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.variablePadding,
            android.R.attr.constantSize, android.R.attr.enterFadeDuration, android.R.attr.exitFadeDuration});
        hasOnePadding = !values.getBoolean(0, false);
        hasOneSize = values.getBoolean(1, false);
        fadeIn = values.getInt(2, 0);
        fadeOut = values.getInt(3, 0);
        values.recycle();
        int depth = parser.getDepth();
        while (nextInside(parser, depth)) {
            if (!parser.getName().equals("item")) {
                continue;
            }
            int[] states = ColorStateList.states(attributes);
            values = resources.obtain(theme, attributes, new int[] {android.R.attr.drawable});
            Drawable drawable = values.getDrawable(0);
            values.recycle();
            if (drawable == null) {
                drawable = inside(resources, parser, theme);
            }
            if (drawable == null) {
                drawable = new ColorDrawable(0);
            }
            addState(states, drawable);
        }
    }

    public int getStateCount() {
        return sets.size();
    }

    public Drawable getStateDrawable(int index) {
        return all.get(index);
    }

    public int[] getStateSet(int index) {
        return sets.get(index);
    }
}

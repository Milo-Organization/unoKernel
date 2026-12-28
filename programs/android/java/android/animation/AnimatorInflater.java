package android.animation;

import android.content.Context;
import android.content.res.ColorStateList;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.util.AttributeSet;
import android.util.TypedValue;
import android.view.animation.AnimationUtils;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;
import uno.PathData;

public class AnimatorInflater {
    private static final int FLOAT = 0;
    private static final int INT = 1;
    private static final int PATH = 2;
    private static final int COLOR = 3;

    public static Animator loadAnimator(Context context, int id) {
        return loadAnimator(context.getResources(), context.getTheme(), id);
    }

    public static Animator loadAnimator(Resources resources, Resources.Theme theme, int id) {
        try (android.content.res.XmlResourceParser parser = resources.getAnimation(id)) {
            begin(parser);
            return read(resources, parser, parser, theme);
        } catch (XmlPullParserException | IOException error) {
            throw new Resources.NotFoundException("Can't load animation resource ID #0x" + Integer.toHexString(id),
                    error);
        }
    }

    private static void begin(XmlPullParser parser) throws XmlPullParserException, IOException {
        while (parser.getEventType() != XmlPullParser.START_TAG) {
            if (parser.next() == XmlPullParser.END_DOCUMENT) {
                throw new XmlPullParserException("No start tag found");
            }
        }
    }

    /** Goes to the next element inside. */
    private static boolean next(XmlPullParser parser, int depth) throws XmlPullParserException, IOException {
        for (int event = parser.next(); event != XmlPullParser.END_DOCUMENT; event = parser.next()) {
            if (event == XmlPullParser.END_TAG && parser.getDepth() <= depth) {
                return false;
            }
            if (event == XmlPullParser.START_TAG) {
                return true;
            }
        }
        return false;
    }

    public static StateListAnimator loadStateListAnimator(Context context, int id) {
        Resources resources = context.getResources();
        StateListAnimator result = new StateListAnimator();
        try (android.content.res.XmlResourceParser parser = resources.getAnimation(id)) {
            begin(parser);
            int depth = parser.getDepth();
            while (next(parser, depth)) {
                int[] states = ColorStateList.states(parser);
                TypedArray values = resources.obtain(context.getTheme(), parser, new int[] {
                    android.R.attr.animation});
                int animation = values.getResourceId(0, 0);
                values.recycle();
                Animator animator = null;
                if (animation != 0) {
                    animator = loadAnimator(context, animation);
                } else if (next(parser, depth + 1)) {
                    animator = read(resources, parser, parser, context.getTheme());
                }
                result.addState(states, animator == null ? new AnimatorSet() : animator);
            }
            return result;
        } catch (XmlPullParserException | IOException error) {
            throw new Resources.NotFoundException("Can't load state list animator resource ID #0x"
                    + Integer.toHexString(id), error);
        }
    }

    private static Animator read(Resources resources, XmlPullParser parser, AttributeSet attributes,
            Resources.Theme theme) throws XmlPullParserException, IOException {
        String name = parser.getName();
        int depth = parser.getDepth();
        if (name.equals("set")) {
            AnimatorSet set = new AnimatorSet();
            TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.ordering});
            boolean isTogether = values.getInt(0, 0) == 0;
            values.recycle();
            List<Animator> parts = new ArrayList<>();
            while (next(parser, depth)) {
                parts.add(read(resources, parser, attributes, theme));
            }
            if (isTogether) {
                set.playTogether(parts);
            } else {
                set.playSequentially(parts);
            }
            return set;
        }
        if (!name.equals("objectAnimator") && !name.equals("animator")) {
            throw new RuntimeException("Unknown animator name: " + name);
        }
        ValueAnimator animator = name.equals("animator") ? new ValueAnimator() : new ObjectAnimator();
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.duration,
            android.R.attr.startOffset, android.R.attr.repeatCount, android.R.attr.repeatMode,
            android.R.attr.valueType, android.R.attr.valueFrom, android.R.attr.valueTo,
            android.R.attr.propertyName, android.R.attr.interpolator, android.R.attr.pathData,
            android.R.attr.propertyXName, android.R.attr.propertyYName});
        animator.setDuration(values.getInt(0, 300));
        animator.setStartDelay(values.getInt(1, 0));
        animator.setRepeatCount(values.getInt(2, 0));
        animator.setRepeatMode(values.getInt(3, ValueAnimator.RESTART));
        int kind = values.getInt(4, -1);
        String property = values.getString(7);
        int interpolator = values.getResourceId(8, 0);
        if (interpolator != 0) {
            animator.setInterpolator(AnimationUtils.loadInterpolator(resources, theme, interpolator));
        }
        String path = values.getString(9);
        if (path != null && animator instanceof ObjectAnimator) {
            android.graphics.Path along = PathData.parse(path).toPath();
            animator.setValues(PropertyValuesHolder.along(values.getString(10), null, along, true),
                    PropertyValuesHolder.along(values.getString(11), null, along, false));
        } else if (values.hasValue(5) || values.hasValue(6)) {
            animator.setValues(holder(values, kind, property == null ? "" : property, 5, 6));
        }
        if (animator instanceof ObjectAnimator && property != null) {
            ((ObjectAnimator) animator).setPropertyName(property);
        }
        values.recycle();
        List<PropertyValuesHolder> holders = new ArrayList<>();
        while (next(parser, depth)) {
            if (parser.getName().equals("propertyValuesHolder")) {
                holders.add(readHolder(resources, parser, attributes, theme));
            }
        }
        if (!holders.isEmpty()) {
            animator.setValues(holders.toArray(new PropertyValuesHolder[0]));
        }
        return animator;
    }

    private static int kindOf(TypedArray values, int index, int kind) {
        TypedValue value = values.peekValue(index);
        return kind >= 0 && kind != 4 || value == null ? kind : uno.Values.isColor(value.type) && value.type
                >= TypedValue.TYPE_FIRST_COLOR_INT ? COLOR : FLOAT;
    }

    private static Object value(TypedArray values, int index, int kind) {
        if (!values.hasValue(index)) {
            return null;
        }
        switch (kind) {
            case INT:
                return values.getType(index) == TypedValue.TYPE_DIMENSION ? (int) values.getDimension(index, 0)
                        : values.getInt(index, 0);
            case COLOR:
                return values.getColor(index, 0);
            case PATH:
                return PathData.parse(values.getString(index));
            default:
                return values.getType(index) == TypedValue.TYPE_DIMENSION ? values.getDimension(index, 0)
                        : values.getFloat(index, 0);
        }
    }

    private static PropertyValuesHolder holder(TypedArray values, int kind, String name, int from, int to) {
        kind = kindOf(values, values.hasValue(from) ? from : to, kind);
        Object one = value(values, from, kind);
        Object two = value(values, to, kind);
        Object[] all = one == null ? new Object[] {two} : two == null ? new Object[] {one} : new Object[] {one, two};
        TypeEvaluator evaluator = kind == COLOR ? new ArgbEvaluator() : kind == PATH ? paths() : null;
        if (kind == FLOAT || kind < 0) {
            float[] numbers = new float[all.length];
            for (int i = 0; i < numbers.length; i++) {
                numbers[i] = (Float) all[i];
            }
            return PropertyValuesHolder.ofFloat(name, numbers);
        }
        if (kind == PATH) {
            return PropertyValuesHolder.ofObject(name, evaluator, all);
        }
        int[] numbers = new int[all.length];
        for (int i = 0; i < numbers.length; i++) {
            numbers[i] = (Integer) all[i];
        }
        PropertyValuesHolder result = PropertyValuesHolder.ofInt(name, numbers);
        result.setEvaluator(evaluator);
        return result;
    }

    private static TypeEvaluator<PathData> paths() {
        return (share, one, two) -> one.fits(two) ? one.mix(two, share) : share < 1 ? one : two;
    }

    private static PropertyValuesHolder readHolder(Resources resources, XmlPullParser parser,
            AttributeSet attributes, Resources.Theme theme) throws XmlPullParserException, IOException {
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.valueType,
            android.R.attr.propertyName, android.R.attr.valueFrom, android.R.attr.valueTo});
        int kind = values.getInt(0, -1);
        String name = values.getString(1);
        PropertyValuesHolder whole = values.hasValue(2) || values.hasValue(3) ? holder(values, kind, name, 2, 3)
                : null;
        values.recycle();
        List<Keyframe> frames = new ArrayList<>();
        int depth = parser.getDepth();
        while (next(parser, depth)) {
            values = resources.obtain(theme, attributes, new int[] {android.R.attr.fraction,
                android.R.attr.value, android.R.attr.interpolator, android.R.attr.valueType});
            int own = kindOf(values, 1, values.getInt(3, kind));
            float share = values.getFloat(0, -1);
            Object value = value(values, 1, own);
            Keyframe frame = own == INT || own == COLOR ? Keyframe.ofInt(share) : own == PATH ? Keyframe.ofObject(
                    share) : Keyframe.ofFloat(share);
            if (value != null) {
                frame.setValue(value);
            }
            int interpolator = values.getResourceId(2, 0);
            if (interpolator != 0) {
                frame.setInterpolator(AnimationUtils.loadInterpolator(resources, theme, interpolator));
            }
            values.recycle();
            kind = own;
            frames.add(frame);
        }
        if (frames.isEmpty()) {
            return whole;
        }
        spread(frames);
        PropertyValuesHolder result = PropertyValuesHolder.ofKeyframe(name, frames.toArray(new Keyframe[0]));
        if (kind == COLOR || kind == PATH) {
            result.setEvaluator(kind == COLOR ? new ArgbEvaluator() : paths());
        }
        return result;
    }

    /** Gives a place to the frames that have none. */
    private static void spread(List<Keyframe> frames) {
        int last = frames.size() - 1;
        if (frames.get(last).getFraction() < 0) {
            frames.get(last).setFraction(1);
        }
        if (frames.get(0).getFraction() < 0) {
            frames.get(0).setFraction(0);
        }
        for (int i = 1; i < last; i++) {
            if (frames.get(i).getFraction() < 0) {
                int next = i;
                while (frames.get(next).getFraction() < 0) {
                    next++;
                }
                float before = frames.get(i - 1).getFraction();
                float step = (frames.get(next).getFraction() - before) / (next - i + 1);
                frames.get(i).setFraction(before + step);
            }
        }
        if (frames.get(0).getFraction() > 0) {
            Keyframe first = frames.get(0).clone();
            first.setFraction(0);
            frames.add(0, first);
        }
    }
}

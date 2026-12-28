package android.view.animation;

import android.content.Context;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.content.res.XmlResourceParser;
import android.os.SystemClock;
import android.util.AttributeSet;
import android.view.Choreographer;
import java.io.IOException;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

public class AnimationUtils {
    public static long currentAnimationTimeMillis() {
        long frame = Choreographer.time();
        return frame == 0 ? SystemClock.uptimeMillis() : frame;
    }

    static float number(Context context, AttributeSet attributes, int name, float fallback) {
        return number(context.getResources(), context.getTheme(), attributes, name, fallback);
    }

    private static float number(Resources resources, Resources.Theme theme, AttributeSet attributes, int name,
            float fallback) {
        TypedArray values = resources.obtain(theme, attributes, new int[] {name});
        float result = values.getFloat(0, fallback);
        values.recycle();
        return result;
    }

    private static void begin(XmlPullParser parser) throws XmlPullParserException, IOException {
        while (parser.getEventType() != XmlPullParser.START_TAG) {
            if (parser.next() == XmlPullParser.END_DOCUMENT) {
                throw new XmlPullParserException("No start tag found");
            }
        }
    }

    public static Animation loadAnimation(Context context, int id) {
        try (XmlResourceParser parser = context.getResources().getAnimation(id)) {
            begin(parser);
            return read(context, parser);
        } catch (XmlPullParserException | IOException error) {
            throw new Resources.NotFoundException("Can't load animation resource ID #0x" + Integer.toHexString(id),
                    error);
        }
    }

    private static Animation read(Context context, XmlResourceParser parser) throws XmlPullParserException,
            IOException {
        switch (parser.getName()) {
            case "set":
                AnimationSet set = new AnimationSet(context, parser);
                int depth = parser.getDepth();
                for (int event = parser.next(); event != XmlPullParser.END_DOCUMENT && !(event
                        == XmlPullParser.END_TAG && parser.getDepth() <= depth); event = parser.next()) {
                    if (event == XmlPullParser.START_TAG) {
                        set.addAnimation(read(context, parser));
                    }
                }
                return set;
            case "alpha":
                return new AlphaAnimation(context, parser);
            case "scale":
                return new ScaleAnimation(context, parser);
            case "rotate":
                return new RotateAnimation(context, parser);
            case "translate":
                return new TranslateAnimation(context, parser);
            default:
                // Others look different on a phone, but nothing depends on them.
                return new AlphaAnimation(1, 1);
        }
    }

    public static LayoutAnimationController loadLayoutAnimation(Context context, int id) {
        return new LayoutAnimationController(new AlphaAnimation(1, 1));
    }

    public static Animation makeInAnimation(Context context, boolean fromLeft) {
        Animation animation = loadAnimation(context, fromLeft ? android.R.anim.slide_in_left
                : android.R.anim.fade_in);
        animation.setInterpolator(new DecelerateInterpolator());
        return animation;
    }

    public static Animation makeOutAnimation(Context context, boolean toRight) {
        Animation animation = loadAnimation(context, toRight ? android.R.anim.slide_out_right
                : android.R.anim.fade_out);
        animation.setInterpolator(new AccelerateInterpolator());
        return animation;
    }

    public static Interpolator loadInterpolator(Context context, int id) {
        return loadInterpolator(context.getResources(), context.getTheme(), id);
    }

    public static Interpolator loadInterpolator(Resources resources, Resources.Theme theme, int id) {
        try (XmlResourceParser parser = resources.getAnimation(id)) {
            begin(parser);
            switch (parser.getName()) {
                case "linearInterpolator":
                    return new LinearInterpolator();
                case "accelerateInterpolator":
                    return new AccelerateInterpolator(number(resources, theme, parser, android.R.attr.factor, 1));
                case "decelerateInterpolator":
                    return new DecelerateInterpolator(number(resources, theme, parser, android.R.attr.factor, 1));
                case "accelerateDecelerateInterpolator":
                    return new AccelerateDecelerateInterpolator();
                case "cycleInterpolator":
                    return new CycleInterpolator(number(resources, theme, parser, android.R.attr.cycles, 1));
                case "anticipateInterpolator":
                    return new AnticipateInterpolator(number(resources, theme, parser, android.R.attr.tension, 2));
                case "overshootInterpolator":
                    return new OvershootInterpolator(number(resources, theme, parser, android.R.attr.tension, 2));
                case "anticipateOvershootInterpolator":
                    return new AnticipateOvershootInterpolator(number(resources, theme, parser,
                            android.R.attr.tension, 2));
                case "bounceInterpolator":
                    return new BounceInterpolator();
                case "pathInterpolator":
                    TypedArray values = resources.obtain(theme, parser, new int[] {android.R.attr.controlX1,
                        android.R.attr.controlY1, android.R.attr.controlX2, android.R.attr.controlY2,
                        android.R.attr.pathData});
                    String path = values.getString(4);
                    Interpolator result = path != null ? new PathInterpolator(uno.PathData.parse(path).toPath())
                            : values.hasValue(2) ? new PathInterpolator(values.getFloat(0, 0), values.getFloat(1, 0),
                            values.getFloat(2, 0), values.getFloat(3, 0)) : new PathInterpolator(values.getFloat(0,
                            0), values.getFloat(1, 0));
                    values.recycle();
                    return result;
                default:
                    throw new RuntimeException("Unknown interpolator name: " + parser.getName());
            }
        } catch (XmlPullParserException | IOException error) {
            throw new Resources.NotFoundException("Can't load animation resource ID #0x" + Integer.toHexString(id),
                    error);
        }
    }
}

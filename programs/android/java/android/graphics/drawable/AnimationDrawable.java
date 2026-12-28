package android.graphics.drawable;

import android.content.res.Resources;
import android.content.res.TypedArray;
import android.os.SystemClock;
import android.util.AttributeSet;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

/** Shows one picture after the other. */
public class AnimationDrawable extends DrawableContainer implements Runnable, Animatable {
    private List<Integer> times = new ArrayList<>();
    private boolean isOnce;
    private boolean isRunning;

    public void addFrame(Drawable frame, int time) {
        add(frame);
        times.add(time);
        if (all.size() == 1) {
            selectDrawable(0);
        }
    }

    @Override
    public void inflate(Resources resources, XmlPullParser parser, AttributeSet attributes, Resources.Theme theme)
            throws XmlPullParserException, IOException {
        super.inflate(resources, parser, attributes, theme);
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.oneshot});
        isOnce = values.getBoolean(0, false);
        values.recycle();
        int depth = parser.getDepth();
        while (nextInside(parser, depth)) {
            values = resources.obtain(theme, attributes, new int[] {android.R.attr.duration,
                android.R.attr.drawable});
            int time = values.getInt(0, 0);
            Drawable frame = values.getDrawable(1);
            values.recycle();
            addFrame(frame == null ? inside(resources, parser, theme) : frame, time);
        }
    }

    public int getNumberOfFrames() {
        return all.size();
    }

    public Drawable getFrame(int index) {
        return all.get(index);
    }

    public int getDuration(int index) {
        return times.get(index);
    }

    public boolean isOneShot() {
        return isOnce;
    }

    public void setOneShot(boolean isOnce) {
        this.isOnce = isOnce;
    }

    @Override
    public void start() {
        if (!isRunning && !all.isEmpty()) {
            isRunning = true;
            show(0);
        }
    }

    @Override
    public void stop() {
        isRunning = false;
        unscheduleSelf(this);
    }

    @Override
    public boolean isRunning() {
        return isRunning;
    }

    private void show(int index) {
        selectDrawable(index);
        unscheduleSelf(this);
        if (isOnce && index == all.size() - 1) {
            isRunning = false;
        } else {
            scheduleSelf(this, SystemClock.uptimeMillis() + times.get(index));
        }
    }

    @Override
    public void run() {
        if (isRunning) {
            show((current() + 1) % all.size());
        }
    }

    @Override
    public boolean setVisible(boolean isVisible, boolean restarts) {
        boolean hasChanged = super.setVisible(isVisible, restarts);
        if (!isVisible) {
            unscheduleSelf(this);
        } else if (isRunning && (restarts || hasChanged)) {
            show(restarts ? 0 : Math.max(0, current()));
        }
        return hasChanged;
    }
}

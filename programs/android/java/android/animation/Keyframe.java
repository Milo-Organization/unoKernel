package android.animation;

public abstract class Keyframe implements Cloneable {
    private static final class Any extends Keyframe {
        private Object value;

        Any(float share, Object value, boolean hasValue, Class<?> kind) {
            super(share, hasValue, kind);
            this.value = value;
        }

        @Override
        public Object getValue() {
            return value;
        }

        @Override
        public void setValue(Object value) {
            this.value = value;
            has = value != null;
        }
    }

    private float share;
    boolean has;
    private final Class<?> kind;
    private TimeInterpolator interpolator;

    Keyframe(float share, boolean has, Class<?> kind) {
        this.share = share;
        this.has = has;
        this.kind = kind;
    }

    public static Keyframe ofInt(float share, int value) {
        return new Any(share, value, true, int.class);
    }

    public static Keyframe ofInt(float share) {
        return new Any(share, null, false, int.class);
    }

    public static Keyframe ofFloat(float share, float value) {
        return new Any(share, value, true, float.class);
    }

    public static Keyframe ofFloat(float share) {
        return new Any(share, null, false, float.class);
    }

    public static Keyframe ofObject(float share, Object value) {
        return new Any(share, value, value != null, value == null ? Object.class : value.getClass());
    }

    public static Keyframe ofObject(float share) {
        return new Any(share, null, false, Object.class);
    }

    public boolean hasValue() {
        return has;
    }

    public abstract Object getValue();

    public abstract void setValue(Object value);

    public float getFraction() {
        return share;
    }

    public void setFraction(float share) {
        this.share = share;
    }

    public TimeInterpolator getInterpolator() {
        return interpolator;
    }

    public void setInterpolator(TimeInterpolator interpolator) {
        this.interpolator = interpolator;
    }

    public Class getType() {
        return kind;
    }

    @Override
    public Keyframe clone() {
        try {
            return (Keyframe) super.clone();
        } catch (CloneNotSupportedException error) {
            throw new AssertionError(error);
        }
    }
}

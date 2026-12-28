package android.animation;

import android.graphics.Path;
import android.graphics.PathMeasure;
import android.graphics.PointF;
import android.util.Property;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

/** A property and the values it goes through. */
public class PropertyValuesHolder implements Cloneable {
    private String name;
    private Property property;
    private Keyframe[] frames = new Keyframe[0];
    private Class<?> kind;
    private TypeEvaluator evaluator;
    private Method setter;
    private Method getter;
    private Class<?> known;
    private TypeConverter converter;
    /** For two properties that follow a path. */
    private Path path;
    private Object value;

    /** Only for reading and writing a property by its name. */
    public PropertyValuesHolder(String name) {
        this.name = name;
    }

    private PropertyValuesHolder(String name, Property property, Class<?> kind, Keyframe[] frames) {
        this.name = property == null ? name : property.getName();
        this.property = property;
        this.kind = kind;
        this.frames = frames;
    }

    private static Keyframe[] frames(Class<?> kind, Object[] values) {
        Keyframe[] frames = new Keyframe[Math.max(2, values.length)];
        for (int i = 0; i < frames.length; i++) {
            // With one value the start is what the property has when it begins.
            Object value = values.length == 1 ? i == 0 ? null : values[0] : i < values.length ? values[i] : null;
            float share = i / (float) (frames.length - 1);
            frames[i] = kind == int.class ? Keyframe.ofInt(share) : kind == float.class ? Keyframe.ofFloat(share)
                    : Keyframe.ofObject(share);
            if (value != null) {
                frames[i].setValue(value);
            }
        }
        return frames;
    }

    private static Object[] box(int[] values) {
        Object[] result = new Object[values.length];
        for (int i = 0; i < result.length; i++) {
            result[i] = values[i];
        }
        return result;
    }

    private static Object[] box(float[] values) {
        Object[] result = new Object[values.length];
        for (int i = 0; i < result.length; i++) {
            result[i] = values[i];
        }
        return result;
    }

    public static PropertyValuesHolder ofInt(String name, int... values) {
        return new PropertyValuesHolder(name, null, int.class, frames(int.class, box(values)));
    }

    public static PropertyValuesHolder ofInt(Property<?, Integer> property, int... values) {
        return new PropertyValuesHolder(null, property, int.class, frames(int.class, box(values)));
    }

    public static PropertyValuesHolder ofFloat(String name, float... values) {
        return new PropertyValuesHolder(name, null, float.class, frames(float.class, box(values)));
    }

    public static PropertyValuesHolder ofFloat(Property<?, Float> property, float... values) {
        return new PropertyValuesHolder(null, property, float.class, frames(float.class, box(values)));
    }

    public static PropertyValuesHolder ofObject(String name, TypeEvaluator evaluator, Object... values) {
        PropertyValuesHolder holder = new PropertyValuesHolder(name, null, Object.class, frames(Object.class,
                values));
        holder.evaluator = evaluator;
        return holder;
    }

    public static <V> PropertyValuesHolder ofObject(Property property, TypeEvaluator<V> evaluator, V... values) {
        PropertyValuesHolder holder = new PropertyValuesHolder(null, property, Object.class, frames(Object.class,
                values));
        holder.evaluator = evaluator;
        return holder;
    }

    public static <T, V> PropertyValuesHolder ofObject(Property<?, V> property, TypeConverter<T, V> converter,
            TypeEvaluator<T> evaluator, T... values) {
        PropertyValuesHolder holder = ofObject((Property) property, (TypeEvaluator) evaluator, (Object[]) values);
        holder.converter = converter;
        return holder;
    }

    public static PropertyValuesHolder ofObject(String name, TypeConverter<PointF, ?> converter, Path path) {
        PropertyValuesHolder holder = new PropertyValuesHolder(name, null, PointF.class, new Keyframe[0]);
        holder.converter = converter;
        holder.path = path;
        return holder;
    }

    public static <V> PropertyValuesHolder ofObject(Property<?, V> property, TypeConverter<PointF, V> converter,
            Path path) {
        PropertyValuesHolder holder = new PropertyValuesHolder(null, property, PointF.class, new Keyframe[0]);
        holder.converter = converter;
        holder.path = path;
        return holder;
    }

    /** One coordinate of a point that moves along a path. */
    static PropertyValuesHolder along(String name, Property property, Path path, boolean isX) {
        PropertyValuesHolder holder = new PropertyValuesHolder(name, property, float.class, new Keyframe[0]);
        holder.path = path;
        holder.converter = new TypeConverter<PointF, Float>(PointF.class, Float.class) {
            @Override
            public Float convert(PointF point) {
                return isX ? point.x : point.y;
            }
        };
        return holder;
    }

    public static PropertyValuesHolder ofKeyframe(String name, Keyframe... frames) {
        return new PropertyValuesHolder(name, null, frames[0].getType(), frames);
    }

    public static PropertyValuesHolder ofKeyframe(Property property, Keyframe... frames) {
        return new PropertyValuesHolder(null, property, frames[0].getType(), frames);
    }

    public void setIntValues(int... values) {
        kind = int.class;
        frames = frames(kind, box(values));
    }

    public void setFloatValues(float... values) {
        kind = float.class;
        frames = frames(kind, box(values));
    }

    public void setKeyframes(Keyframe... frames) {
        kind = frames[0].getType();
        this.frames = frames;
    }

    public void setObjectValues(Object... values) {
        kind = Object.class;
        frames = frames(kind, values);
    }

    public void setEvaluator(TypeEvaluator evaluator) {
        this.evaluator = evaluator;
    }

    public void setConverter(TypeConverter converter) {
        this.converter = converter;
    }

    public void setPropertyName(String name) {
        this.name = name;
    }

    public String getPropertyName() {
        return name;
    }

    public void setProperty(Property property) {
        this.property = property;
    }

    /** Whether the first or the last value has to be read from the target. */
    void prepare(Object target) {
        for (Keyframe frame : frames) {
            if (!frame.hasValue() && target != null) {
                frame.setValue(property == null ? read(target) : property.get(target));
                frame.has = false;
            }
        }
    }

    private static Class<?> small(Class<?> kind) {
        return kind == Float.class ? float.class : kind == Integer.class ? int.class : kind;
    }

    private void find(Object target) {
        if (known == target.getClass()) {
            return;
        }
        known = target.getClass();
        String end = name.isEmpty() ? "" : Character.toUpperCase(name.charAt(0)) + name.substring(1);
        for (Class<?> each = known; each != null; each = each.getSuperclass()) {
            for (Method method : each.getDeclaredMethods()) {
                Class<?>[] wanted = method.getParameterTypes();
                if (setter == null && method.getName().equals("set" + end) && wanted.length == 1 && (kind == null
                        || small(kind) == small(wanted[0]) || !kind.isPrimitive() && !wanted[0].isPrimitive()
                        || kind == float.class && wanted[0] == int.class || kind == Object.class)) {
                    setter = method;
                }
                if (getter == null && wanted.length == 0 && (method.getName().equals("get" + end)
                        || method.getName().equals("is" + end))) {
                    getter = method;
                }
            }
        }
        if (setter != null) {
            setter.setAccessible(true);
        }
        if (getter != null) {
            getter.setAccessible(true);
        }
    }

    public Object read(Object target) {
        find(target);
        try {
            return getter == null ? 0f : getter.invoke(target);
        } catch (IllegalAccessException | InvocationTargetException error) {
            throw new RuntimeException(error);
        }
    }

    public void write(Object target, Object value) {
        find(target);
        if (setter == null) {
            android.util.Log.w("PropertyValuesHolder", "Method set" + name + " not found on target "
                    + target.getClass());
            return;
        }
        try {
            boolean needsInt = setter.getParameterTypes()[0] == int.class && value instanceof Float;
            setter.invoke(target, needsInt ? (Object) ((Float) value).intValue() : value);
        } catch (IllegalAccessException | InvocationTargetException error) {
            throw new RuntimeException(error);
        }
    }

    /** Works out the value for a moment. */
    void move(float share) {
        if (path != null) {
            PathMeasure measure = new PathMeasure(path, false);
            float[] place = new float[2];
            measure.getPosTan(share * measure.getLength(), place, null);
            value = new PointF(place[0], place[1]);
        } else {
            value = between(share);
        }
        if (converter != null) {
            value = converter.convert(value);
        }
    }

    private Object between(float share) {
        int next = 1;
        while (next < frames.length - 1 && share >= frames[next].getFraction()) {
            next++;
        }
        Keyframe from = frames[next - 1];
        Keyframe to = frames[next];
        float distance = to.getFraction() - from.getFraction();
        float inside = distance == 0 ? 1 : (share - from.getFraction()) / distance;
        if (to.getInterpolator() != null) {
            inside = to.getInterpolator().getInterpolation(inside);
        }
        Object one = from.getValue();
        Object two = to.getValue();
        if (evaluator != null) {
            return evaluator.evaluate(inside, one, two);
        }
        if (one instanceof Integer && two instanceof Integer) {
            int start = (Integer) one;
            return start + (int) (inside * ((Integer) two - start));
        }
        if (one instanceof Number && two instanceof Number) {
            float start = ((Number) one).floatValue();
            return start + inside * (((Number) two).floatValue() - start);
        }
        return inside < 1 ? one : two;
    }

    void apply(Object target) {
        if (property != null) {
            property.set(target, value);
        } else if (name != null && !name.isEmpty()) {
            write(target, value);
        }
    }

    Object value() {
        return value;
    }

    @Override
    public PropertyValuesHolder clone() {
        try {
            PropertyValuesHolder copy = (PropertyValuesHolder) super.clone();
            copy.frames = new Keyframe[frames.length];
            for (int i = 0; i < frames.length; i++) {
                copy.frames[i] = frames[i].clone();
            }
            return copy;
        } catch (CloneNotSupportedException error) {
            throw new AssertionError(error);
        }
    }

    @Override
    public String toString() {
        return name + ": " + value;
    }
}

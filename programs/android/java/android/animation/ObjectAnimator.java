package android.animation;

import android.graphics.Path;
import android.util.Property;
import java.lang.ref.WeakReference;

public final class ObjectAnimator extends ValueAnimator {
    private WeakReference<Object> target;
    private String name;

    public ObjectAnimator() {
    }

    private ObjectAnimator(Object target, PropertyValuesHolder... values) {
        this.target = target == null ? null : new WeakReference<>(target);
        name = values.length == 0 ? null : values[0].getPropertyName();
        setValues(values);
    }

    public static ObjectAnimator ofInt(Object target, String name, int... values) {
        return new ObjectAnimator(target, PropertyValuesHolder.ofInt(name, values));
    }

    public static <T> ObjectAnimator ofInt(T target, Property<T, Integer> property, int... values) {
        return new ObjectAnimator(target, PropertyValuesHolder.ofInt(property, values));
    }

    public static ObjectAnimator ofArgb(Object target, String name, int... values) {
        ObjectAnimator animator = ofInt(target, name, values);
        animator.setEvaluator(new ArgbEvaluator());
        return animator;
    }

    public static <T> ObjectAnimator ofArgb(T target, Property<T, Integer> property, int... values) {
        ObjectAnimator animator = ofInt(target, property, values);
        animator.setEvaluator(new ArgbEvaluator());
        return animator;
    }

    public static ObjectAnimator ofFloat(Object target, String name, float... values) {
        return new ObjectAnimator(target, PropertyValuesHolder.ofFloat(name, values));
    }

    public static ObjectAnimator ofFloat(Object target, String nameX, String nameY, Path path) {
        return new ObjectAnimator(target, PropertyValuesHolder.along(nameX, null, path, true),
                PropertyValuesHolder.along(nameY, null, path, false));
    }

    public static <T> ObjectAnimator ofFloat(T target, Property<T, Float> property, float... values) {
        return new ObjectAnimator(target, PropertyValuesHolder.ofFloat(property, values));
    }

    public static <T> ObjectAnimator ofFloat(T target, Property<T, Float> x, Property<T, Float> y, Path path) {
        return new ObjectAnimator(target, PropertyValuesHolder.along(null, x, path, true),
                PropertyValuesHolder.along(null, y, path, false));
    }

    public static ObjectAnimator ofObject(Object target, String name, TypeEvaluator evaluator, Object... values) {
        return new ObjectAnimator(target, PropertyValuesHolder.ofObject(name, evaluator, values));
    }

    public static <T, V> ObjectAnimator ofObject(T target, Property<T, V> property, TypeEvaluator<V> evaluator,
            V... values) {
        return new ObjectAnimator(target, PropertyValuesHolder.ofObject(property, evaluator, values));
    }

    public static <T, V> ObjectAnimator ofObject(T target, Property<T, V> property,
            TypeConverter<android.graphics.PointF, V> converter, Path path) {
        return new ObjectAnimator(target, PropertyValuesHolder.ofObject(property, converter, path));
    }

    public static ObjectAnimator ofPropertyValuesHolder(Object target, PropertyValuesHolder... values) {
        return new ObjectAnimator(target, values);
    }

    public void setPropertyName(String name) {
        this.name = name;
        if (values.length > 0) {
            values[0].setPropertyName(name);
            setValues(values);
        }
    }

    public void setProperty(Property property) {
        name = property.getName();
        if (values.length > 0) {
            values[0].setProperty(property);
        }
    }

    public String getPropertyName() {
        return name;
    }

    @Override
    public void setIntValues(int... numbers) {
        if (values.length == 0) {
            setValues(PropertyValuesHolder.ofInt(name, numbers));
        } else {
            super.setIntValues(numbers);
        }
    }

    @Override
    public void setFloatValues(float... numbers) {
        if (values.length == 0) {
            setValues(PropertyValuesHolder.ofFloat(name, numbers));
        } else {
            super.setFloatValues(numbers);
        }
    }

    public Object getTarget() {
        return target == null ? null : target.get();
    }

    @Override
    public void setTarget(Object target) {
        if (getTarget() != target) {
            if (isStarted()) {
                cancel();
            }
            this.target = target == null ? null : new WeakReference<>(target);
        }
    }

    public void setAutoCancel(boolean isOn) {
    }

    @Override
    void initAnimation() {
        Object to = getTarget();
        for (PropertyValuesHolder value : values) {
            value.prepare(to);
        }
        super.initAnimation();
    }

    @Override
    public ObjectAnimator setDuration(long duration) {
        super.setDuration(duration);
        return this;
    }

    @Override
    void animateValue(float place) {
        super.animateValue(place);
        Object to = getTarget();
        if (to == null) {
            return;
        }
        for (PropertyValuesHolder value : values) {
            value.apply(to);
        }
    }

    @Override
    public ObjectAnimator clone() {
        return (ObjectAnimator) super.clone();
    }
}

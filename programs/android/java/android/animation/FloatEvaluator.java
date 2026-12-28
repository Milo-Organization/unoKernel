package android.animation;

public class FloatEvaluator implements TypeEvaluator<Number> {
    @Override
    public Float evaluate(float share, Number start, Number end) {
        return start.floatValue() + share * (end.floatValue() - start.floatValue());
    }
}

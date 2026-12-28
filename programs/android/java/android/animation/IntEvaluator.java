package android.animation;

public class IntEvaluator implements TypeEvaluator<Integer> {
    @Override
    public Integer evaluate(float share, Integer start, Integer end) {
        return (int) (start + share * (end - start));
    }
}

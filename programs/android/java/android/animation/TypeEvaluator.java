package android.animation;

public interface TypeEvaluator<T> {
    T evaluate(float share, T start, T end);
}

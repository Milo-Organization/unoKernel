package android.graphics;

public class ColorMatrix {
    private final float[] values = new float[20];

    public ColorMatrix() {
        reset();
    }

    public ColorMatrix(float[] values) {
        set(values);
    }

    public ColorMatrix(ColorMatrix other) {
        set(other);
    }

    public final float[] getArray() {
        return values;
    }

    public void reset() {
        java.util.Arrays.fill(values, 0);
        setScale(1, 1, 1, 1);
    }

    public void set(ColorMatrix other) {
        set(other.values);
    }

    public void set(float[] values) {
        System.arraycopy(values, 0, this.values, 0, 20);
    }

    public void setScale(float red, float green, float blue, float alpha) {
        java.util.Arrays.fill(values, 0);
        values[0] = red;
        values[6] = green;
        values[12] = blue;
        values[18] = alpha;
    }

    public void setSaturation(float amount) {
        reset();
        float rest = 1 - amount;
        float[] shares = {0.213f * rest, 0.715f * rest, 0.072f * rest};
        for (int row = 0; row < 3; row++) {
            for (int column = 0; column < 3; column++) {
                values[row * 5 + column] = shares[column] + (row == column ? amount : 0);
            }
        }
    }

    public void setRotate(int axis, float degrees) {
        reset();
        double angle = Math.toRadians(degrees);
        float cos = (float) Math.cos(angle);
        float sin = (float) Math.sin(angle);
        int one = (axis + 1) % 3;
        int two = (axis + 2) % 3;
        values[one * 5 + one] = cos;
        values[two * 5 + two] = cos;
        values[one * 5 + two] = sin;
        values[two * 5 + one] = -sin;
    }

    public void setConcat(ColorMatrix one, ColorMatrix two) {
        float[] a = one.values;
        float[] b = two.values;
        float[] result = new float[20];
        for (int row = 0; row < 4; row++) {
            for (int column = 0; column < 5; column++) {
                float sum = column == 4 ? a[row * 5 + 4] : 0;
                for (int i = 0; i < 4; i++) {
                    sum += a[row * 5 + i] * b[i * 5 + column];
                }
                result[row * 5 + column] = sum;
            }
        }
        set(result);
    }

    public void preConcat(ColorMatrix other) {
        setConcat(this, other);
    }

    public void postConcat(ColorMatrix other) {
        setConcat(other, this);
    }
}

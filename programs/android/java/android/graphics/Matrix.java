package android.graphics;

public class Matrix {
    public static final int MSCALE_X = 0;
    public static final int MSKEW_X = 1;
    public static final int MTRANS_X = 2;
    public static final int MSKEW_Y = 3;
    public static final int MSCALE_Y = 4;
    public static final int MTRANS_Y = 5;
    public static final int MPERSP_0 = 6;
    public static final int MPERSP_1 = 7;
    public static final int MPERSP_2 = 8;

    /** The first two lines. The last one is always 0, 0, 1 here. */
    final float[] values = {1, 0, 0, 0, 1, 0};

    public enum ScaleToFit {
        FILL, START, CENTER, END
    }

    public Matrix() {
    }

    public Matrix(Matrix other) {
        set(other);
    }

    public void set(Matrix other) {
        if (other == null) {
            reset();
        } else {
            System.arraycopy(other.values, 0, values, 0, 6);
        }
    }

    private void set(float a, float b, float c, float d, float e, float f) {
        values[0] = a;
        values[1] = b;
        values[2] = c;
        values[3] = d;
        values[4] = e;
        values[5] = f;
    }

    public void reset() {
        set(1, 0, 0, 0, 1, 0);
    }

    public boolean isIdentity() {
        return isMove() && values[2] == 0 && values[5] == 0;
    }

    /** Whether this only moves things. */
    final boolean isMove() {
        return values[0] == 1 && values[1] == 0 && values[3] == 0 && values[4] == 1;
    }

    public boolean isAffine() {
        return true;
    }

    public boolean rectStaysRect() {
        return values[1] == 0 && values[3] == 0 || values[0] == 0 && values[4] == 0;
    }

    /** Puts the product of two matrices into one, which can be one of both. */
    static void multiply(float[] result, float[] one, float[] two) {
        float a = one[0] * two[0] + one[1] * two[3];
        float b = one[0] * two[1] + one[1] * two[4];
        float c = one[0] * two[2] + one[1] * two[5] + one[2];
        float d = one[3] * two[0] + one[4] * two[3];
        float e = one[3] * two[1] + one[4] * two[4];
        float f = one[3] * two[2] + one[4] * two[5] + one[5];
        result[0] = a;
        result[1] = b;
        result[2] = c;
        result[3] = d;
        result[4] = e;
        result[5] = f;
    }

    public boolean setConcat(Matrix one, Matrix two) {
        multiply(values, one.values, two.values);
        return true;
    }

    public boolean preConcat(Matrix other) {
        multiply(values, values, other.values);
        return true;
    }

    public boolean postConcat(Matrix other) {
        multiply(values, other.values, values);
        return true;
    }

    private static final class Part {
        static Matrix move(float x, float y) {
            Matrix matrix = new Matrix();
            matrix.setTranslate(x, y);
            return matrix;
        }

        static Matrix scale(float x, float y, float centerX, float centerY) {
            Matrix matrix = new Matrix();
            matrix.setScale(x, y, centerX, centerY);
            return matrix;
        }

        static Matrix rotate(float degrees, float centerX, float centerY) {
            Matrix matrix = new Matrix();
            matrix.setRotate(degrees, centerX, centerY);
            return matrix;
        }

        static Matrix skew(float x, float y, float centerX, float centerY) {
            Matrix matrix = new Matrix();
            matrix.setSkew(x, y, centerX, centerY);
            return matrix;
        }
    }

    public void setTranslate(float x, float y) {
        set(1, 0, x, 0, 1, y);
    }

    public void setScale(float x, float y) {
        set(x, 0, 0, 0, y, 0);
    }

    public void setScale(float x, float y, float centerX, float centerY) {
        set(x, 0, centerX - x * centerX, 0, y, centerY - y * centerY);
    }

    public void setRotate(float degrees) {
        setRotate(degrees, 0, 0);
    }

    public void setRotate(float degrees, float centerX, float centerY) {
        double angle = Math.toRadians(degrees);
        float turns = degrees / 90;
        boolean isStraight = turns == (int) turns;
        float sin = isStraight ? Math.round(Math.sin(angle)) : (float) Math.sin(angle);
        float cos = isStraight ? Math.round(Math.cos(angle)) : (float) Math.cos(angle);
        setSinCos(sin, cos, centerX, centerY);
    }

    public void setSinCos(float sin, float cos) {
        setSinCos(sin, cos, 0, 0);
    }

    public void setSinCos(float sin, float cos, float centerX, float centerY) {
        set(cos, -sin, centerX - cos * centerX + sin * centerY, sin, cos, centerY - sin * centerX - cos * centerY);
    }

    public void setSkew(float x, float y) {
        setSkew(x, y, 0, 0);
    }

    public void setSkew(float x, float y, float centerX, float centerY) {
        set(1, x, -x * centerY, y, 1, -y * centerX);
    }

    public boolean preTranslate(float x, float y) {
        values[2] += values[0] * x + values[1] * y;
        values[5] += values[3] * x + values[4] * y;
        return true;
    }

    public boolean postTranslate(float x, float y) {
        values[2] += x;
        values[5] += y;
        return true;
    }

    public boolean preScale(float x, float y) {
        return preScale(x, y, 0, 0);
    }

    public boolean preScale(float x, float y, float centerX, float centerY) {
        return preConcat(Part.scale(x, y, centerX, centerY));
    }

    public boolean postScale(float x, float y) {
        return postScale(x, y, 0, 0);
    }

    public boolean postScale(float x, float y, float centerX, float centerY) {
        return postConcat(Part.scale(x, y, centerX, centerY));
    }

    public boolean preRotate(float degrees) {
        return preRotate(degrees, 0, 0);
    }

    public boolean preRotate(float degrees, float centerX, float centerY) {
        return preConcat(Part.rotate(degrees, centerX, centerY));
    }

    public boolean postRotate(float degrees) {
        return postRotate(degrees, 0, 0);
    }

    public boolean postRotate(float degrees, float centerX, float centerY) {
        return postConcat(Part.rotate(degrees, centerX, centerY));
    }

    public boolean preSkew(float x, float y) {
        return preConcat(Part.skew(x, y, 0, 0));
    }

    public boolean postSkew(float x, float y) {
        return postConcat(Part.skew(x, y, 0, 0));
    }

    public boolean invert(Matrix result) {
        return invert(values, result == null ? new float[6] : result.values);
    }

    static boolean invert(float[] from, float[] result) {
        float a = from[0];
        float b = from[1];
        float c = from[2];
        float d = from[3];
        float e = from[4];
        float f = from[5];
        float size = a * e - b * d;
        if (size == 0 || Float.isNaN(size)) {
            return false;
        }
        result[0] = e / size;
        result[1] = -b / size;
        result[2] = (b * f - c * e) / size;
        result[3] = -d / size;
        result[4] = a / size;
        result[5] = (c * d - a * f) / size;
        return true;
    }

    public boolean setRectToRect(RectF from, RectF to, ScaleToFit fit) {
        if (from.isEmpty()) {
            reset();
            return false;
        }
        float x = to.width() / from.width();
        float y = to.height() / from.height();
        if (fit == ScaleToFit.FILL) {
            set(x, 0, to.left - from.left * x, 0, y, to.top - from.top * y);
            return true;
        }
        float scale = Math.min(x, y);
        float share = fit == ScaleToFit.START ? 0 : fit == ScaleToFit.CENTER ? 0.5f : 1;
        float left = to.left - from.left * scale + (to.width() - from.width() * scale) * share;
        float top = to.top - from.top * scale + (to.height() - from.height() * scale) * share;
        set(scale, 0, left, 0, scale, top);
        return true;
    }

    public void mapPoints(float[] to, int toStart, float[] from, int fromStart, int count) {
        for (int i = 0; i < count; i++) {
            float x = from[fromStart + 2 * i];
            float y = from[fromStart + 2 * i + 1];
            to[toStart + 2 * i] = x * values[0] + y * values[1] + values[2];
            to[toStart + 2 * i + 1] = x * values[3] + y * values[4] + values[5];
        }
    }

    public void mapPoints(float[] to, float[] from) {
        mapPoints(to, 0, from, 0, from.length / 2);
    }

    public void mapPoints(float[] points) {
        mapPoints(points, points);
    }

    public void mapVectors(float[] points) {
        for (int i = 0; i + 1 < points.length; i += 2) {
            float x = points[i];
            points[i] = x * values[0] + points[i + 1] * values[1];
            points[i + 1] = x * values[3] + points[i + 1] * values[4];
        }
    }

    public float mapRadius(float radius) {
        return radius * (float) Math.sqrt(Math.abs(values[0] * values[4] - values[1] * values[3]));
    }

    public boolean mapRect(RectF to, RectF from) {
        map(values, to, from.left, from.top, from.right, from.bottom);
        return rectStaysRect();
    }

    public boolean mapRect(RectF rect) {
        return mapRect(rect, rect);
    }

    /** The area that a turned rectangle needs. */
    static void map(float[] values, RectF to, float left, float top, float right, float bottom) {
        float a = left * values[0];
        float b = right * values[0];
        float c = top * values[1];
        float d = bottom * values[1];
        float e = left * values[3];
        float f = right * values[3];
        float g = top * values[4];
        float h = bottom * values[4];
        to.set(Math.min(a, b) + Math.min(c, d) + values[2], Math.min(e, f) + Math.min(g, h) + values[5],
                Math.max(a, b) + Math.max(c, d) + values[2], Math.max(e, f) + Math.max(g, h) + values[5]);
    }

    public void getValues(float[] result) {
        System.arraycopy(values, 0, result, 0, 6);
        result[6] = 0;
        result[7] = 0;
        result[8] = 1;
    }

    public void setValues(float[] values) {
        float last = values[8] == 0 ? 1 : values[8];
        for (int i = 0; i < 6; i++) {
            this.values[i] = values[i] / last;
        }
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Matrix && java.util.Arrays.equals(((Matrix) other).values, values);
    }

    @Override
    public int hashCode() {
        return java.util.Arrays.hashCode(values);
    }

    @Override
    public String toString() {
        return "Matrix" + java.util.Arrays.toString(values);
    }
}

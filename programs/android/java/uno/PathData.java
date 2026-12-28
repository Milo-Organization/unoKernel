package uno;

import android.graphics.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/** Reads the short text that describes a path, such as "M0,0 L10,10 z". */
public final class PathData {
    private final String kinds;
    private final float[][] values;

    private PathData(String kinds, float[][] values) {
        this.kinds = kinds;
        this.values = values;
    }

    public static PathData parse(String text) {
        StringBuilder kinds = new StringBuilder();
        List<float[]> values = new ArrayList<>();
        int at = 0;
        float[] numbers = new float[16];
        while (at < text.length()) {
            char kind = text.charAt(at++);
            if ("MmLlHhVvCcSsQqTtAaZz".indexOf(kind) < 0) {
                continue;
            }
            int count = 0;
            while (at < text.length()) {
                char letter = text.charAt(at);
                if (letter == ' ' || letter == ',' || letter == '\n' || letter == '\t' || letter == '\r') {
                    at++;
                    continue;
                }
                int end = letter == '-' || letter == '+' ? at + 1 : at;
                boolean isFlag = (kind == 'a' || kind == 'A') && (count % 7 == 3 || count % 7 == 4);
                boolean hasPoint = false;
                while (end < text.length() && !(isFlag && end > at)) {
                    char next = text.charAt(end);
                    if (next == '.' && !hasPoint) {
                        hasPoint = true;
                    } else if ((next == 'e' || next == 'E') && end > at) {
                        hasPoint = true;
                        if (end + 1 < text.length() && (text.charAt(end + 1) == '-' || text.charAt(end + 1) == '+')) {
                            end++;
                        }
                    } else if (next < '0' || next > '9') {
                        break;
                    }
                    end++;
                }
                if (end == at || end == at + 1 && (letter == '-' || letter == '+')) {
                    break;
                }
                if (count == numbers.length) {
                    numbers = Arrays.copyOf(numbers, 2 * count);
                }
                numbers[count++] = Float.parseFloat(text.substring(at, end));
                at = end;
            }
            kinds.append(kind);
            values.add(Arrays.copyOf(numbers, count));
        }
        return new PathData(kinds.toString(), values.toArray(new float[0][]));
    }

    /** Whether one can change into the other. */
    public boolean fits(PathData other) {
        if (!kinds.equals(other.kinds)) {
            return false;
        }
        for (int i = 0; i < values.length; i++) {
            if (values[i].length != other.values[i].length) {
                return false;
            }
        }
        return true;
    }

    /** What is between two of them. */
    public PathData mix(PathData other, float share) {
        float[][] result = new float[values.length][];
        for (int i = 0; i < result.length; i++) {
            result[i] = new float[values[i].length];
            for (int j = 0; j < result[i].length; j++) {
                result[i][j] = values[i][j] + (other.values[i][j] - values[i][j]) * share;
            }
        }
        return new PathData(kinds, result);
    }

    public Path toPath() {
        Path path = new Path();
        addTo(path);
        return path;
    }

    public void addTo(Path path) {
        float x = 0;
        float y = 0;
        float startX = 0;
        float startY = 0;
        // The point that the next smooth curve mirrors.
        float mirrorX = 0;
        float mirrorY = 0;
        char last = 'M';
        for (int i = 0; i < values.length; i++) {
            char kind = kinds.charAt(i);
            float[] v = values[i];
            char big = Character.toUpperCase(kind);
            if (big == 'Z') {
                path.close();
                x = startX;
                y = startY;
                last = 'Z';
                continue;
            }
            int size = big == 'H' || big == 'V' ? 1 : big == 'C' ? 6 : big == 'S' || big == 'Q' ? 4 : big == 'A' ? 7
                    : 2;
            for (int k = 0; k + size <= v.length; k += size) {
                float baseX = kind == big ? 0 : x;
                float baseY = kind == big ? 0 : y;
                float endX = baseX + v[k + Math.max(0, size - 2)];
                float endY = baseY + v[k + size - 1];
                switch (big) {
                    case 'M':
                        if (k == 0) {
                            path.moveTo(endX, endY);
                            startX = endX;
                            startY = endY;
                        } else {
                            path.lineTo(endX, endY);
                        }
                        break;
                    case 'H':
                        endY = y;
                        path.lineTo(endX, endY);
                        break;
                    case 'V':
                        endX = x;
                        path.lineTo(endX, endY);
                        break;
                    case 'L':
                        path.lineTo(endX, endY);
                        break;
                    case 'C':
                        mirrorX = baseX + v[k + 2];
                        mirrorY = baseY + v[k + 3];
                        path.cubicTo(baseX + v[k], baseY + v[k + 1], mirrorX, mirrorY, endX, endY);
                        break;
                    case 'S':
                        boolean wasCubic = last == 'C' || last == 'S';
                        float firstX = wasCubic ? 2 * x - mirrorX : x;
                        float firstY = wasCubic ? 2 * y - mirrorY : y;
                        mirrorX = baseX + v[k];
                        mirrorY = baseY + v[k + 1];
                        path.cubicTo(firstX, firstY, mirrorX, mirrorY, endX, endY);
                        break;
                    case 'Q':
                        mirrorX = baseX + v[k];
                        mirrorY = baseY + v[k + 1];
                        path.quadTo(mirrorX, mirrorY, endX, endY);
                        break;
                    case 'T':
                        boolean wasQuad = last == 'Q' || last == 'T';
                        mirrorX = wasQuad ? 2 * x - mirrorX : x;
                        mirrorY = wasQuad ? 2 * y - mirrorY : y;
                        path.quadTo(mirrorX, mirrorY, endX, endY);
                        break;
                    default:
                        arc(path, x, y, endX, endY, v[k], v[k + 1], v[k + 2], v[k + 3] != 0, v[k + 4] != 0);
                }
                x = endX;
                y = endY;
                last = big;
            }
        }
    }

    /** Makes curves of a part of an ellipse that is given by its two ends. */
    private static void arc(Path path, float fromX, float fromY, float toX, float toY, float radiusX, float radiusY,
            float degrees, boolean isLarge, boolean goesClockwise) {
        double a = Math.abs(radiusX);
        double b = Math.abs(radiusY);
        if (a == 0 || b == 0 || fromX == toX && fromY == toY) {
            path.lineTo(toX, toY);
            return;
        }
        double turn = Math.toRadians(degrees);
        double cos = Math.cos(turn);
        double sin = Math.sin(turn);
        double halfX = (fromX - toX) / 2.0;
        double halfY = (fromY - toY) / 2.0;
        double x = cos * halfX + sin * halfY;
        double y = -sin * halfX + cos * halfY;
        double tooSmall = x * x / (a * a) + y * y / (b * b);
        if (tooSmall > 1) {
            a *= Math.sqrt(tooSmall);
            b *= Math.sqrt(tooSmall);
        }
        double under = a * a * y * y + b * b * x * x;
        double factor = Math.sqrt(Math.max(0, (a * a * b * b - under) / under)) * (isLarge == goesClockwise ? -1 : 1);
        double centerX = factor * a * y / b;
        double centerY = -factor * b * x / a;
        double middleX = cos * centerX - sin * centerY + (fromX + toX) / 2.0;
        double middleY = sin * centerX + cos * centerY + (fromY + toY) / 2.0;
        double start = Math.atan2((y - centerY) / b, (x - centerX) / a);
        double sweep = Math.atan2((-y - centerY) / b, (-x - centerX) / a) - start;
        if (goesClockwise && sweep < 0) {
            sweep += 2 * Math.PI;
        } else if (!goesClockwise && sweep > 0) {
            sweep -= 2 * Math.PI;
        }
        int count = (int) Math.ceil(Math.abs(sweep) / (Math.PI / 2) - 1e-6);
        double step = sweep / count;
        double reach = 4.0 / 3 * Math.tan(step / 4);
        for (int i = 0; i < count; i++) {
            double one = start + i * step;
            double two = one + step;
            double x1 = Math.cos(one) - reach * Math.sin(one);
            double y1 = Math.sin(one) + reach * Math.cos(one);
            double x2 = Math.cos(two) + reach * Math.sin(two);
            double y2 = Math.sin(two) - reach * Math.cos(two);
            boolean isLast = i == count - 1;
            double x3 = Math.cos(two);
            double y3 = Math.sin(two);
            path.cubicTo((float) (middleX + cos * a * x1 - sin * b * y1), (float) (middleY + sin * a * x1 + cos * b
                    * y1), (float) (middleX + cos * a * x2 - sin * b * y2), (float) (middleY + sin * a * x2 + cos
                    * b * y2), isLast ? toX : (float) (middleX + cos * a * x3 - sin * b * y3), isLast ? toY
                    : (float) (middleY + sin * a * x3 + cos * b * y3));
        }
    }
}

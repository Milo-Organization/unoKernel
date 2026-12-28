package android.graphics;

import java.util.ArrayList;
import java.util.List;

public class PathMeasure {
    public static final int POSITION_MATRIX_FLAG = 1;
    public static final int TANGENT_MATRIX_FLAG = 2;

    /** Each part has points that are close together: x, y, and how far it is to there. */
    private final List<float[]> parts = new ArrayList<>();
    private int current;

    public PathMeasure() {
    }

    public PathMeasure(Path path, boolean isClosed) {
        setPath(path, isClosed);
    }

    public void setPath(Path path, boolean isClosed) {
        parts.clear();
        current = 0;
        if (path == null) {
            return;
        }
        List<Float> points = new ArrayList<>();
        int place = 0;
        for (int i = 0; i < path.kindCount; i++) {
            byte kind = path.kinds[i];
            float[] p = path.points;
            if (kind == Path.MOVE) {
                finish(points, isClosed);
                add(points, p[place], p[place + 1]);
            } else if (kind == Path.CLOSE) {
                if (!points.isEmpty()) {
                    add(points, points.get(0), points.get(1));
                }
            } else {
                int count = kind == Path.LINE ? 1 : 32;
                float x = points.get(points.size() - 3);
                float y = points.get(points.size() - 2);
                for (int step = 1; step <= count; step++) {
                    float t = step / (float) count;
                    float r = 1 - t;
                    if (kind == Path.LINE) {
                        add(points, p[place], p[place + 1]);
                    } else if (kind == Path.QUAD) {
                        add(points, r * r * x + 2 * r * t * p[place] + t * t * p[place + 2],
                                r * r * y + 2 * r * t * p[place + 1] + t * t * p[place + 3]);
                    } else {
                        float a = r * r * r;
                        float b = 3 * r * r * t;
                        float c = 3 * r * t * t;
                        float d = t * t * t;
                        add(points, a * x + b * p[place] + c * p[place + 2] + d * p[place + 4],
                                a * y + b * p[place + 1] + c * p[place + 3] + d * p[place + 5]);
                    }
                }
            }
            place += Path.length(kind);
        }
        finish(points, isClosed);
    }

    private static void add(List<Float> points, float x, float y) {
        float length = 0;
        int size = points.size();
        if (size > 0) {
            length = points.get(size - 1) + PointF.length(x - points.get(size - 3), y - points.get(size - 2));
        }
        points.add(x);
        points.add(y);
        points.add(length);
    }

    private void finish(List<Float> points, boolean isClosed) {
        if (isClosed && !points.isEmpty()) {
            add(points, points.get(0), points.get(1));
        }
        if (points.size() > 3 && points.get(points.size() - 1) > 0) {
            float[] all = new float[points.size()];
            for (int i = 0; i < all.length; i++) {
                all[i] = points.get(i);
            }
            parts.add(all);
        }
        points.clear();
    }

    public float getLength() {
        if (current >= parts.size()) {
            return 0;
        }
        float[] part = parts.get(current);
        return part[part.length - 1];
    }

    public boolean nextContour() {
        current++;
        return current < parts.size();
    }

    public boolean isClosed() {
        if (current >= parts.size()) {
            return false;
        }
        float[] part = parts.get(current);
        return part[0] == part[part.length - 3] && part[1] == part[part.length - 2];
    }

    /** The number of the point behind a place. */
    private static int find(float[] part, float distance) {
        int place = 3;
        while (place + 3 < part.length && part[place + 2] < distance) {
            place += 3;
        }
        return place;
    }

    public boolean getPosTan(float distance, float[] position, float[] tangent) {
        if (current >= parts.size()) {
            return false;
        }
        float[] part = parts.get(current);
        distance = Math.max(0, Math.min(getLength(), distance));
        int next = find(part, distance);
        float x = part[next] - part[next - 3];
        float y = part[next + 1] - part[next - 2];
        float length = Math.max(part[next + 2] - part[next - 1], 1e-9f);
        float share = (distance - part[next - 1]) / length;
        if (position != null) {
            position[0] = part[next - 3] + x * share;
            position[1] = part[next - 2] + y * share;
        }
        if (tangent != null) {
            tangent[0] = x / length;
            tangent[1] = y / length;
        }
        return true;
    }

    public boolean getMatrix(float distance, Matrix matrix, int flags) {
        float[] position = new float[2];
        float[] tangent = new float[2];
        if (!getPosTan(distance, position, tangent)) {
            return false;
        }
        matrix.reset();
        if ((flags & TANGENT_MATRIX_FLAG) != 0) {
            matrix.setSinCos(tangent[1], tangent[0]);
        }
        if ((flags & POSITION_MATRIX_FLAG) != 0) {
            matrix.postTranslate(position[0], position[1]);
        }
        return true;
    }

    public boolean getSegment(float start, float end, Path result, boolean isNew) {
        start = Math.max(0, start);
        end = Math.min(getLength(), end);
        if (start >= end) {
            return false;
        }
        float[] part = parts.get(current);
        float[] position = new float[2];
        getPosTan(start, position, null);
        if (isNew || result.isEmpty()) {
            result.moveTo(position[0], position[1]);
        } else {
            result.lineTo(position[0], position[1]);
        }
        for (int i = find(part, start); i < part.length && part[i + 2] < end; i += 3) {
            if (part[i + 2] > start) {
                result.lineTo(part[i], part[i + 1]);
            }
        }
        getPosTan(end, position, null);
        result.lineTo(position[0], position[1]);
        return true;
    }
}

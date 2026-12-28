package android.graphics;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;

/** A picture where only some parts get larger. */
public class NinePatch {
    private final Bitmap bitmap;
    private final int[] columns;
    private final int[] rows;
    private final Rect padding = new Rect();
    private final float scale;

    public NinePatch(Bitmap bitmap, byte[] chunk, String name) {
        this(bitmap, chunk, 1);
    }

    public NinePatch(Bitmap bitmap, byte[] chunk, float scale) {
        this.bitmap = bitmap;
        this.scale = scale;
        // The numbers have the order of the computer that packed the app, except in the file.
        columns = new int[chunk[1]];
        rows = new int[chunk[2]];
        ByteBuffer data = ByteBuffer.wrap(chunk).order(ByteOrder.BIG_ENDIAN);
        data.position(12);
        padding.left = data.getInt();
        padding.right = data.getInt();
        padding.top = data.getInt();
        padding.bottom = data.getInt();
        data.getInt();
        for (int i = 0; i < columns.length; i++) {
            columns[i] = data.getInt();
        }
        for (int i = 0; i < rows.length; i++) {
            rows[i] = data.getInt();
        }
    }

    /** The part of a PNG file that says what gets larger. */
    public static byte[] find(byte[] file) {
        ByteBuffer data = ByteBuffer.wrap(file).order(ByteOrder.BIG_ENDIAN);
        int place = 8;
        while (place + 12 <= file.length) {
            int size = data.getInt(place);
            if (size < 0 || place + 12 + size > file.length) {
                return null;
            }
            if (data.getInt(place + 4) == 0x6E705463) {
                return java.util.Arrays.copyOfRange(file, place + 8, place + 8 + size);
            }
            place += 12 + size;
        }
        return null;
    }

    public static boolean isNinePatchChunk(byte[] chunk) {
        return chunk != null && chunk.length >= 32;
    }

    public int getWidth() {
        return Math.round(bitmap.width * scale);
    }

    public int getHeight() {
        return Math.round(bitmap.height * scale);
    }

    public Rect getPadding() {
        return new Rect(Math.round(padding.left * scale), Math.round(padding.top * scale),
                Math.round(padding.right * scale), Math.round(padding.bottom * scale));
    }

    /** Where the parts of one side go: a place in the picture, then one on the screen. */
    private float[] split(int[] edges, int size, float from, float room) {
        float stretching = 0;
        for (int i = 0; i + 1 < edges.length; i += 2) {
            stretching += edges[i + 1] - edges[i];
        }
        float fixed = (size - stretching) * scale;
        float each = fixed > room ? room / (size - stretching) : scale;
        float grown = stretching == 0 ? 0 : Math.max(0, room - fixed) / stretching;
        float[] result = new float[2 * edges.length + 4];
        result[1] = from;
        float before = 0;
        float at = from;
        for (int i = 0; i <= edges.length; i++) {
            float edge = i < edges.length ? edges[i] : size;
            at += (edge - before) * (i % 2 == 0 ? each : grown);
            before = edge;
            result[2 * i + 2] = edge;
            result[2 * i + 3] = i == edges.length ? from + room : at;
        }
        return result;
    }

    public void draw(Canvas canvas, Rect place, Paint paint) {
        float[] x = split(columns, bitmap.width, place.left, place.width());
        float[] y = split(rows, bitmap.height, place.top, place.height());
        RectF to = new RectF();
        Rect from = new Rect();
        for (int row = 0; row + 3 < y.length; row += 2) {
            for (int column = 0; column + 3 < x.length; column += 2) {
                from.set((int) x[column], (int) y[row], (int) x[column + 2], (int) y[row + 2]);
                to.set(x[column + 1], y[row + 1], x[column + 3], y[row + 3]);
                if (!from.isEmpty() && !to.isEmpty()) {
                    canvas.drawBitmap(bitmap, from, to, paint);
                }
            }
        }
    }

    public void draw(Canvas canvas, RectF place, Paint paint) {
        Rect whole = new Rect();
        place.round(whole);
        draw(canvas, whole, paint);
    }

    public void draw(Canvas canvas, Rect place) {
        draw(canvas, place, null);
    }
}


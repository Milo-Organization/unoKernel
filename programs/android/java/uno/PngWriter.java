package uno;

import android.graphics.Bitmap;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.OutputStream;

/** Writes pictures as PNG files. The data in them is not packed. */
public final class PngWriter {
    private static final int[] TABLE = new int[256];

    static {
        for (int i = 0; i < 256; i++) {
            int value = i;
            for (int bit = 0; bit < 8; bit++) {
                value = (value & 1) != 0 ? value >>> 1 ^ 0xEDB88320 : value >>> 1;
            }
            TABLE[i] = value;
        }
    }

    private PngWriter() {
    }

    private static void number(OutputStream stream, int value) throws IOException {
        stream.write(value >>> 24);
        stream.write(value >>> 16);
        stream.write(value >>> 8);
        stream.write(value);
    }

    private static void chunk(OutputStream stream, String kind, byte[] data) throws IOException {
        byte[] name = kind.getBytes("UTF-8");
        int sum = -1;
        for (byte each : name) {
            sum = sum >>> 8 ^ TABLE[(sum ^ each) & 0xFF];
        }
        for (byte each : data) {
            sum = sum >>> 8 ^ TABLE[(sum ^ each) & 0xFF];
        }
        number(stream, data.length);
        stream.write(name);
        stream.write(data);
        number(stream, ~sum);
    }

    public static void write(Bitmap bitmap, OutputStream stream) throws IOException {
        int width = bitmap.getWidth();
        int height = bitmap.getHeight();
        stream.write(new byte[] {(byte) 0x89, 'P', 'N', 'G', 13, 10, 26, 10});
        ByteArrayOutputStream header = new ByteArrayOutputStream();
        number(header, width);
        number(header, height);
        header.write(new byte[] {8, 6, 0, 0, 0});
        chunk(stream, "IHDR", header.toByteArray());
        byte[] rows = new byte[height * (width * 4 + 1)];
        int[] colors = new int[width];
        int place = 0;
        for (int y = 0; y < height; y++) {
            bitmap.getPixels(colors, 0, width, 0, y, width, 1);
            place++;
            for (int color : colors) {
                rows[place++] = (byte) (color >> 16);
                rows[place++] = (byte) (color >> 8);
                rows[place++] = (byte) color;
                rows[place++] = (byte) (color >>> 24);
            }
        }
        ByteArrayOutputStream data = new ByteArrayOutputStream(rows.length + rows.length / 1000 + 64);
        data.write(0x78);
        data.write(1);
        int one = 1;
        int two = 0;
        for (byte each : rows) {
            one = (one + (each & 0xFF)) % 65521;
            two = (two + one) % 65521;
        }
        for (int start = 0; start < rows.length; start += 65535) {
            int size = Math.min(65535, rows.length - start);
            data.write(start + size == rows.length ? 1 : 0);
            data.write(size);
            data.write(size >> 8);
            data.write(~size);
            data.write(~size >> 8);
            data.write(rows, start, size);
        }
        number(data, two << 16 | one);
        chunk(stream, "IDAT", data.toByteArray());
        chunk(stream, "IEND", new byte[0]);
    }
}

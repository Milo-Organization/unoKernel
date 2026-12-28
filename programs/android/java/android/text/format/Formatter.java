package android.text.format;

import android.content.Context;

public final class Formatter {
    private Formatter() {
    }

    public static String formatFileSize(Context context, long size) {
        String[] units = {"B", "kB", "MB", "GB", "TB", "PB"};
        double value = size;
        int unit = 0;
        while (Math.abs(value) > 900 && unit < units.length - 1) {
            value /= 1000;
            unit++;
        }
        String form = unit == 0 || value >= 100 ? "%.0f %s" : value >= 10 ? "%.1f %s" : "%.2f %s";
        return String.format(form, value, units[unit]);
    }

    public static String formatShortFileSize(Context context, long size) {
        return formatFileSize(context, size);
    }

    public static String formatIpAddress(int address) {
        return (address & 255) + "." + (address >> 8 & 255) + "." + (address >> 16 & 255) + "." + (address >>> 24);
    }
}


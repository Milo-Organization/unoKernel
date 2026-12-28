package uno;

import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.drawable.AdaptiveIconDrawable;
import android.graphics.drawable.Drawable;
import java.io.BufferedReader;
import java.io.DataInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.FileReader;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;

/**
 * The apps that the user has installed. Each one has three files in the folder for apps, which
 * begin with the name of its package:
 *
 * <ul>
 * <li>{@code .apk} is the app itself.
 * <li>{@code .txt} has lines with its name, its version and the number of that version.
 * <li>{@code .icon} has 96 by 96 pixels, with blue, green, red and an unused byte for each one.
 * </ul>
 *
 * A folder with the same name has what the app saves. The desktop reads these files as well.
 */
final class Shelf {
    /** Both sides of an icon. */
    static final int ICON = 96;
    private static final int LONGEST_LABEL = 60;

    /** An app that is there. */
    static final class Item {
        final String name;
        String label;
        String version = "";
        long number;
        long size;
        Bitmap icon;

        Item(String name) {
            this.name = name;
            this.label = name;
        }
    }

    private final String folder;

    Shelf(String folder) {
        this.folder = folder;
    }

    /** Writes the app that this program was started with to a file. */
    private static native boolean save(String path);

    /** From now on, the app only gets to see its own folder and its own file. That cannot be undone. */
    static native void confine(String folder, String app);

    /** Says that an app runs in this program. It fails if another one runs the same app. */
    static native boolean claim(String name);

    /** How many classes of Android the app mentions that are not there. */
    static native int missing();

    /** Whether some of the app is made for one kind of processor. */
    static native boolean hasMachineCode();

    private File file(String name, String ending) {
        return new File(folder, name + ending);
    }

    String path(String name) {
        return file(name, ".apk").getPath();
    }

    /** All apps, sorted by what they are called. */
    List<Item> all() {
        List<Item> items = new ArrayList<>();
        String[] names = new File(folder).list();
        for (String name : names == null ? new String[0] : names) {
            if (name.endsWith(".txt")) {
                Item item = find(name.substring(0, name.length() - 4));
                if (item != null) {
                    items.add(item);
                }
            }
        }
        items.sort((one, other) -> one.label.compareToIgnoreCase(other.label));
        return items;
    }

    Item find(String name) {
        File app = file(name, ".apk");
        File about = file(name, ".txt");
        if (!app.isFile() || !about.isFile()) {
            return null;
        }
        Item item = new Item(name);
        item.size = app.length();
        try (BufferedReader reader = new BufferedReader(new FileReader(about))) {
            item.label = reader.readLine();
            item.version = reader.readLine();
            item.number = Long.parseLong(reader.readLine());
        } catch (IOException | NumberFormatException error) {
            item.label = item.label == null ? name : item.label;
            item.version = item.version == null ? "" : item.version;
        }
        item.icon = readIcon(file(name, ".icon"));
        return item;
    }

    private static Bitmap readIcon(File file) {
        byte[] bytes = new byte[ICON * ICON * 4];
        int[] pixels = new int[ICON * ICON];
        try (DataInputStream stream = new DataInputStream(new FileInputStream(file))) {
            stream.readFully(bytes);
        } catch (IOException error) {
            return null;
        }
        for (int i = 0; i < pixels.length; i++) {
            pixels[i] = Color.rgb(bytes[4 * i + 2] & 255, bytes[4 * i + 1] & 255, bytes[4 * i] & 255);
        }
        return Bitmap.createBitmap(pixels, ICON, ICON, Bitmap.Config.ARGB_8888);
    }

    /** Adds the app that this program was started with, or replaces an older one. */
    void install(Item item) throws IOException {
        new File(folder).mkdirs();
        int[] pixels = new int[ICON * ICON];
        item.icon.getPixels(pixels, 0, ICON, 0, 0, ICON, ICON);
        byte[] bytes = new byte[4 * pixels.length];
        for (int i = 0; i < pixels.length; i++) {
            bytes[4 * i] = (byte) pixels[i];
            bytes[4 * i + 1] = (byte) (pixels[i] >> 8);
            bytes[4 * i + 2] = (byte) (pixels[i] >> 16);
        }
        if (!save(path(item.name))) {
            throw new IOException("The file cannot be saved. Maybe the disk is full.");
        }
        write(file(item.name, ".icon"), bytes);
        String about = item.label + "\n" + item.version + "\n" + item.number + "\n";
        // The app counts as installed from here on.
        write(file(item.name, ".txt"), about.getBytes("UTF-8"));
    }

    private static void write(File file, byte[] bytes) throws IOException {
        try (FileOutputStream stream = new FileOutputStream(file)) {
            stream.write(bytes);
        }
    }

    /** Deletes an app and everything that it has saved. */
    boolean remove(String name) {
        boolean isDone = file(name, ".txt").delete();
        file(name, ".icon").delete();
        isDone &= file(name, ".apk").delete();
        File data = new File(folder, name);
        return (!data.exists() || clear(data)) && isDone;
    }

    private static boolean clear(File file) {
        File[] inside = file.listFiles();
        boolean isDone = true;
        for (File each : inside == null ? new File[0] : inside) {
            isDone &= clear(each);
        }
        return file.delete() && isDone;
    }

    /** Whether a name can be the one of a package. It becomes the name of files. */
    static boolean isName(String name) {
        return name.length() <= 80 && name.matches("[A-Za-z][A-Za-z0-9_]*(\\.[A-Za-z][A-Za-z0-9_]*)+");
    }

    /** One line of text that fits below an icon. */
    static String clean(CharSequence text) {
        StringBuilder clean = new StringBuilder();
        for (char letter : text.toString().trim().toCharArray()) {
            clean.append(letter < ' ' ? ' ' : letter);
        }
        clean.setLength(Math.min(clean.length(), LONGEST_LABEL));
        return clean.toString();
    }

    /** Draws an icon to all edges, since the desktop cuts out its own shapes. */
    static Bitmap draw(Drawable icon) {
        Bitmap picture = Bitmap.createBitmap(ICON, ICON, Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(picture);
        if (icon instanceof AdaptiveIconDrawable) {
            AdaptiveIconDrawable layers = (AdaptiveIconDrawable) icon;
            canvas.drawColor(Color.WHITE);
            for (Drawable layer : new Drawable[] {layers.getBackground(), layers.getForeground()}) {
                if (layer != null) {
                    layer.setBounds(-ICON / 4, -ICON / 4, ICON * 5 / 4, ICON * 5 / 4);
                    layer.draw(canvas);
                }
            }
            return picture;
        }
        icon.setBounds(0, 0, ICON, ICON);
        icon.draw(canvas);
        int last = ICON - 1;
        boolean isSquare = Color.alpha(picture.getPixel(0, 0)) == 255 && Color.alpha(picture.getPixel(last, 0)) == 255
                && Color.alpha(picture.getPixel(0, last)) == 255 && Color.alpha(picture.getPixel(last, last)) == 255;
        if (!isSquare) {
            canvas.drawColor(Color.WHITE);
            icon.setBounds(ICON / 6, ICON / 6, ICON - ICON / 6, ICON - ICON / 6);
            icon.draw(canvas);
        }
        return picture;
    }
}

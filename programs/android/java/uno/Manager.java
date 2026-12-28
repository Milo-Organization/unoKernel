package uno;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.pm.ApplicationInfo;
import android.graphics.Bitmap;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.ViewGroup;
import android.widget.BaseAdapter;
import android.widget.ImageView;
import android.widget.ListView;
import android.widget.TextView;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import org.xmlpull.v1.XmlPullParserException;

/** Installs apps, and shows which ones there are. */
public final class Manager extends Activity {
    /** The folder for apps. */
    static String folder;
    /** Whether there is an app to install. It stays until that is answered, even if the screen gets made anew. */
    static boolean hasNew;

    private Shelf shelf;
    private List<Shelf.Item> items = new ArrayList<>();
    private final BaseAdapter lines = new BaseAdapter() {
        @Override
        public int getCount() {
            return items.size();
        }

        @Override
        public Object getItem(int place) {
            return items.get(place);
        }

        @Override
        public long getItemId(int place) {
            return place;
        }

        @Override
        public View getView(int place, View old, ViewGroup parent) {
            View line = old != null ? old : getLayoutInflater().inflate(R.layout.look_app, parent, false);
            Shelf.Item item = items.get(place);
            describe(line, item);
            return line;
        }
    };

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        shelf = new Shelf(folder);
        setContentView(R.layout.look_apps);
        ListView list = findViewById(android.R.id.list);
        list.setEmptyView(findViewById(android.R.id.empty));
        list.setAdapter(lines);
        list.setOnItemClickListener((parent, view, place, id) -> show(items.get(place)));
        refresh();
        if (hasNew) {
            offer();
        }
    }

    private void refresh() {
        items = shelf.all();
        lines.notifyDataSetChanged();
    }

    private static String size(long bytes) {
        return bytes >= 10_000_000 ? bytes / 1_000_000 + " MB" : bytes >= 100_000 ? bytes / 1_000_000 + "." + bytes
                / 100_000 % 10 + " MB" : Math.max(1, bytes / 1000) + " kB";
    }

    private static void describe(View line, Shelf.Item item) {
        ImageView icon = line.findViewById(android.R.id.icon);
        GradientDrawable shape = new GradientDrawable();
        shape.setCornerRadius(14);
        icon.setBackground(shape);
        icon.setClipToOutline(true);
        icon.setImageBitmap(item.icon);
        ((TextView) line.findViewById(android.R.id.text1)).setText(item.label);
        String version = item.version.isEmpty() ? "" : "Version " + item.version + "  ·  ";
        ((TextView) line.findViewById(android.R.id.text2)).setText(version + size(item.size));
    }

    /** A question with the app at its top. */
    private AlertDialog.Builder about(Shelf.Item item, String message) {
        View head = getLayoutInflater().inflate(R.layout.look_app, null);
        head.setPadding(24, 24, 24, 4);
        describe(head, item);
        return new AlertDialog.Builder(this).setCustomTitle(head).setMessage(message);
    }

    private void open(Shelf.Item item) {
        if (Outside.start(shelf.path(item.name), "")) {
            finish();
        } else {
            App.say(item.label + " cannot be opened.");
        }
    }

    private void show(Shelf.Item item) {
        about(item, item.name).setPositiveButton("Open", (dialog, which) -> open(item)).setNeutralButton("Uninstall",
                (dialog, which) -> askToRemove(item)).setNegativeButton("Close", null).show();
    }

    private void askToRemove(Shelf.Item item) {
        about(item, "Uninstall this app? Everything that it has saved gets deleted too.").setPositiveButton(
                "Uninstall", (dialog, which) -> {
                    App.say(shelf.remove(item.name) ? item.label + " is gone." : "Not everything could be deleted.");
                    refresh();
                }).setNegativeButton("Cancel", null).show();
    }

    // ---- A new app ----

    private void refuse(String reason) {
        new AlertDialog.Builder(this).setTitle("This app cannot be installed").setMessage(reason).setPositiveButton(
                "Close", (dialog, which) -> hasNew = false).setOnCancelListener(dialog -> hasNew = false).show();
    }

    /** Asks whether to install the app that the program was started with. */
    private void offer() {
        Manifest manifest;
        try {
            manifest = new Manifest(1);
        } catch (XmlPullParserException | RuntimeException error) {
            refuse("Its file is damaged.");
            return;
        }
        ApplicationInfo info = manifest.app.applicationInfo;
        if (!Shelf.isName(manifest.app.packageName)) {
            refuse("Its file is damaged.");
            return;
        }
        if (info.minSdkVersion > Build.VERSION.SDK_INT) {
            refuse("It is made for a newer version of Android.");
            return;
        }
        if (manifest.first() == null) {
            refuse("It has nothing that can be opened.");
            return;
        }
        Shelf.Item item = new Shelf.Item(manifest.app.packageName);
        item.label = Shelf.clean(info.loadLabel(getPackageManager()));
        item.version = manifest.app.versionName == null ? "" : Shelf.clean(manifest.app.versionName);
        item.number = manifest.app.versionCode;
        item.size = new java.io.File(newFile()).length();
        item.icon = icon(info);
        Shelf.Item old = shelf.find(item.name);
        String question = old == null ? "Install this app?" : old.number > item.number
                ? "A newer version of this app is installed. Replace it? What it has saved stays."
                : "Update this app? What it has saved stays.";
        about(item, question + problems()).setPositiveButton(old == null ? "Install" : "Replace",
                (dialog, which) -> install(item)).setNegativeButton("Cancel", (dialog, which) -> hasNew = false)
                .setOnCancelListener(dialog -> hasNew = false).show();
    }

    /** The file of the new app. */
    private static String newFile() {
        return App.get().manifest().app.applicationInfo.sourceDir;
    }

    private Bitmap icon(ApplicationInfo info) {
        Drawable icon = null;
        try {
            icon = info.icon == 0 ? null : getDrawable(info.icon);
        } catch (RuntimeException error) {
            // An app without a good icon still works.
        }
        return Shelf.draw(icon != null ? icon : getPackageManager().getDefaultActivityIcon());
    }

    /** What the user should know before. */
    private static String problems() {
        int missing = Shelf.missing();
        if (Shelf.hasMachineCode()) {
            return "\n\nParts of it are made for the processors of phones. Those do not run here, so it may not work.";
        }
        return missing == 0 ? "" : "\n\nIt mentions " + missing + (missing == 1 ? " part" : " parts")
                + " of Android that are not there yet, so it may not work.";
    }

    private void install(Shelf.Item item) {
        hasNew = false;
        try {
            shelf.install(item);
        } catch (IOException error) {
            refuse(error.getMessage());
            return;
        }
        refresh();
        about(item, "The app is installed. You can find it in the launcher.").setPositiveButton("Open",
                (dialog, which) -> open(item)).setNegativeButton("Done", null).show();
    }
}

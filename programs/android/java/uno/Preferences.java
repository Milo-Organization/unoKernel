package uno;

import android.content.SharedPreferences;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.net.URLDecoder;
import java.net.URLEncoder;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/** Settings of an app. They are in a text file with one line for each: a kind, the name and the value. */
public final class Preferences implements SharedPreferences {
    private final File file;
    private Map<String, Object> all = new HashMap<>();
    private final List<OnSharedPreferenceChangeListener> listeners = new ArrayList<>();

    public Preferences(File file) {
        this.file = file;
        if (file.exists()) {
            try {
                read();
            } catch (IOException | RuntimeException error) {
                android.util.Log.w("Preferences", "Could not read " + file, error);
            }
        }
    }

    private static String clean(String text) throws IOException {
        return URLEncoder.encode(text, "UTF-8");
    }

    private void read() throws IOException {
        byte[] data = new byte[(int) file.length()];
        try (FileInputStream stream = new FileInputStream(file)) {
            int place = 0;
            for (int count = 1; count > 0 && place < data.length; place += Math.max(0, count)) {
                count = stream.read(data, place, data.length - place);
            }
        }
        for (String line : new String(data, "UTF-8").split("\n")) {
            String[] parts = line.split(" ", -1);
            if (parts.length < 2) {
                continue;
            }
            String key = URLDecoder.decode(parts[1], "UTF-8");
            String text = parts.length > 2 ? URLDecoder.decode(parts[2], "UTF-8") : "";
            switch (parts[0]) {
                case "text":
                    all.put(key, text);
                    break;
                case "int":
                    all.put(key, Integer.valueOf(text));
                    break;
                case "long":
                    all.put(key, Long.valueOf(text));
                    break;
                case "float":
                    all.put(key, Float.valueOf(text));
                    break;
                case "flag":
                    all.put(key, Boolean.valueOf(text));
                    break;
                case "set":
                    Set<String> set = new HashSet<>();
                    for (int i = 2; i < parts.length; i++) {
                        set.add(URLDecoder.decode(parts[i], "UTF-8"));
                    }
                    all.put(key, set);
                    break;
                default:
            }
        }
    }

    private synchronized boolean write() {
        StringBuilder text = new StringBuilder();
        try {
            for (Map.Entry<String, Object> entry : all.entrySet()) {
                Object value = entry.getValue();
                String kind = value instanceof String ? "text" : value instanceof Integer ? "int"
                        : value instanceof Long ? "long" : value instanceof Float ? "float"
                        : value instanceof Boolean ? "flag" : "set";
                text.append(kind).append(' ').append(clean(entry.getKey()));
                if (value instanceof Set) {
                    for (Object each : (Set<?>) value) {
                        text.append(' ').append(clean((String) each));
                    }
                } else {
                    text.append(' ').append(clean(value.toString()));
                }
                text.append('\n');
            }
            file.getParentFile().mkdirs();
            try (FileOutputStream stream = new FileOutputStream(file)) {
                stream.write(text.toString().getBytes("UTF-8"));
            }
            return true;
        } catch (IOException error) {
            android.util.Log.w("Preferences", "Could not write " + file, error);
            return false;
        }
    }

    private synchronized <T> T get(String key, T fallback) {
        Object value = all.get(key);
        return value == null ? fallback : (T) value;
    }

    @Override
    public synchronized Map<String, ?> getAll() {
        return new HashMap<>(all);
    }

    @Override
    public String getString(String key, String fallback) {
        return get(key, fallback);
    }

    @Override
    public Set<String> getStringSet(String key, Set<String> fallback) {
        return get(key, fallback);
    }

    @Override
    public int getInt(String key, int fallback) {
        return get(key, fallback);
    }

    @Override
    public long getLong(String key, long fallback) {
        return get(key, fallback);
    }

    @Override
    public float getFloat(String key, float fallback) {
        return get(key, fallback);
    }

    @Override
    public boolean getBoolean(String key, boolean fallback) {
        return get(key, fallback);
    }

    @Override
    public synchronized boolean contains(String key) {
        return all.containsKey(key);
    }

    @Override
    public synchronized void registerOnSharedPreferenceChangeListener(OnSharedPreferenceChangeListener listener) {
        listeners.add(listener);
    }

    @Override
    public synchronized void unregisterOnSharedPreferenceChangeListener(OnSharedPreferenceChangeListener listener) {
        listeners.remove(listener);
    }

    @Override
    public Editor edit() {
        return new Changes();
    }

    private final class Changes implements Editor {
        /** Null for what goes away. */
        private final Map<String, Object> changes = new HashMap<>();
        private boolean isEmptied;

        private Editor put(String key, Object value) {
            changes.put(key, value);
            return this;
        }

        @Override
        public Editor putString(String key, String value) {
            return put(key, value);
        }

        @Override
        public Editor putStringSet(String key, Set<String> value) {
            return put(key, value == null ? null : new HashSet<>(value));
        }

        @Override
        public Editor putInt(String key, int value) {
            return put(key, value);
        }

        @Override
        public Editor putLong(String key, long value) {
            return put(key, value);
        }

        @Override
        public Editor putFloat(String key, float value) {
            return put(key, value);
        }

        @Override
        public Editor putBoolean(String key, boolean value) {
            return put(key, value);
        }

        @Override
        public Editor remove(String key) {
            return put(key, null);
        }

        @Override
        public Editor clear() {
            isEmptied = true;
            return this;
        }

        @Override
        public boolean commit() {
            List<String> changed = new ArrayList<>();
            List<OnSharedPreferenceChangeListener> waiting;
            synchronized (Preferences.this) {
                Map<String, Object> next = isEmptied ? new HashMap<>() : new HashMap<>(all);
                for (Map.Entry<String, Object> change : changes.entrySet()) {
                    String key = change.getKey();
                    Object value = change.getValue();
                    if (!java.util.Objects.equals(value, all.get(key))) {
                        changed.add(key);
                    }
                    if (value == null) {
                        next.remove(key);
                    } else {
                        next.put(key, value);
                    }
                }
                all = next;
                waiting = new ArrayList<>(listeners);
            }
            changes.clear();
            isEmptied = false;
            boolean isWritten = write();
            if (!waiting.isEmpty() && !changed.isEmpty()) {
                Runnable tell = () -> {
                    for (String key : changed) {
                        for (OnSharedPreferenceChangeListener listener : waiting) {
                            listener.onSharedPreferenceChanged(Preferences.this, key);
                        }
                    }
                };
                if (android.os.Looper.getMainLooper().isCurrentThread()) {
                    tell.run();
                } else {
                    new android.os.Handler(android.os.Looper.getMainLooper()).post(tell);
                }
            }
            return isWritten;
        }

        @Override
        public void apply() {
            commit();
        }
    }
}

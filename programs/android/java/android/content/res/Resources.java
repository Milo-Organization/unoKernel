package android.content.res;

import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.drawable.BitmapDrawable;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.Drawable;
import android.util.AttributeSet;
import android.util.DisplayMetrics;
import android.util.TypedValue;
import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.lang.ref.WeakReference;
import java.util.HashMap;
import java.util.Map;
import org.xmlpull.v1.XmlPullParserException;
import uno.Packed;
import uno.Values;
import uno.XmlFile;

public class Resources {
    public static final int ID_NULL = 0;

    public static class NotFoundException extends RuntimeException {
        public NotFoundException() {
        }

        public NotFoundException(String name) {
            super(name);
        }

        public NotFoundException(String name, Exception cause) {
            super(name, cause);
        }
    }

    private static final Resources SYSTEM = new Resources(new AssetManager(), new DisplayMetrics(),
            new Configuration());
    private static final Map<String, WeakReference<Bitmap>> PICTURES = new HashMap<>();
    private final AssetManager assets;
    private final DisplayMetrics metrics = new DisplayMetrics();
    private final Configuration configuration = new Configuration();

    public Resources(AssetManager assets, DisplayMetrics metrics, Configuration configuration) {
        this.assets = assets;
        updateConfiguration(configuration, metrics);
    }

    public static Resources getSystem() {
        return SYSTEM;
    }

    public final AssetManager getAssets() {
        return assets;
    }

    public DisplayMetrics getDisplayMetrics() {
        return metrics;
    }

    public Configuration getConfiguration() {
        return configuration;
    }

    public void updateConfiguration(Configuration configuration, DisplayMetrics metrics) {
        if (configuration != null) {
            this.configuration.setTo(configuration);
        }
        if (metrics != null) {
            this.metrics.setTo(metrics);
        }
        if (this != SYSTEM && SYSTEM != null) {
            SYSTEM.updateConfiguration(configuration, metrics);
        }
    }

    // Values.

    private static NotFoundException wrong(int id, int kind) {
        return new NotFoundException("Resource ID #0x" + Integer.toHexString(id) + " type #0x"
                + Integer.toHexString(kind) + " is not valid");
    }

    public CharSequence getText(int id) {
        return Values.text(Values.find(id, null), 0, null);
    }

    public CharSequence getText(int id, CharSequence fallback) {
        try {
            return id == 0 ? fallback : getText(id);
        } catch (NotFoundException error) {
            return fallback;
        }
    }

    public String getString(int id) {
        return getText(id).toString();
    }

    public String getString(int id, Object... values) {
        return String.format(configuration.locale, getString(id), values);
    }

    public CharSequence getQuantityText(int id, int quantity) {
        int[] group = Packed.group(id);
        if (group == null) {
            throw new NotFoundException("Plural resource ID #0x" + Integer.toHexString(id));
        }
        int wanted = 0x01000004 + form(quantity);
        int[] other = null;
        for (int i = 2; i < group.length; i += 3) {
            if (group[i] == wanted) {
                return item(group, i + 1);
            }
            if (group[i] == 0x01000004) {
                other = new int[] {i + 1};
            }
        }
        if (other == null) {
            throw new NotFoundException("Plural resource ID #0x" + Integer.toHexString(id) + " quantity=" + quantity);
        }
        return item(group, other[0]);
    }

    /** Which form of a word goes with a number: 0 other, 2 one, 3 two, 4 few and 5 many. */
    private int form(int number) {
        int ten = number % 10;
        int hundred = number % 100;
        switch (configuration.locale.getLanguage()) {
            case "ja":
            case "zh":
            case "ko":
            case "vi":
            case "th":
            case "id":
                return 0;
            case "fr":
            case "pt":
                return number == 0 || number == 1 ? 2 : 0;
            case "ru":
            case "uk":
                return ten == 1 && hundred != 11 ? 2 : ten >= 2 && ten <= 4 && (hundred < 12 || hundred > 14) ? 4 : 5;
            case "pl":
                return number == 1 ? 2 : ten >= 2 && ten <= 4 && (hundred < 12 || hundred > 14) ? 4 : 5;
            case "cs":
            case "sk":
                return number == 1 ? 2 : number >= 2 && number <= 4 ? 4 : 0;
            default:
                return number == 1 ? 2 : 0;
        }
    }

    public String getQuantityString(int id, int quantity) {
        return getQuantityText(id, quantity).toString();
    }

    public String getQuantityString(int id, int quantity, Object... values) {
        return String.format(configuration.locale, getQuantityString(id, quantity), values);
    }

    /** What an item of a list stands for. Its kind and its value are at a place. */
    private static int[] itemValue(int[] group, int at) {
        int kind = group[at];
        int data = group[at + 1];
        if (kind == TypedValue.TYPE_REFERENCE) {
            return data == 0 ? new int[Packed.VALUE_SIZE] : Packed.value(data, null);
        }
        return new int[] {kind, data, group[1], 0, 0};
    }

    private static String item(int[] group, int at) {
        return Values.text(itemValue(group, at), 0, null);
    }

    private static int[] list(int id) {
        int[] group = Packed.group(id);
        if (group == null) {
            throw new NotFoundException("Array resource ID #0x" + Integer.toHexString(id));
        }
        return group;
    }

    public String[] getStringArray(int id) {
        int[] group = list(id);
        String[] result = new String[(group.length - 2) / 3];
        for (int i = 0; i < result.length; i++) {
            result[i] = item(group, 3 + 3 * i);
        }
        return result;
    }

    public CharSequence[] getTextArray(int id) {
        return getStringArray(id);
    }

    public int[] getIntArray(int id) {
        int[] group = list(id);
        int[] result = new int[(group.length - 2) / 3];
        for (int i = 0; i < result.length; i++) {
            result[i] = itemValue(group, 3 + 3 * i)[Packed.DATA];
        }
        return result;
    }

    public TypedArray obtainTypedArray(int id) {
        int[] group = list(id);
        int count = (group.length - 2) / 3;
        int[] numbers = new int[count * Packed.VALUE_SIZE];
        for (int i = 0; i < count; i++) {
            System.arraycopy(itemValue(group, 3 + 3 * i), 0, numbers, i * Packed.VALUE_SIZE, Packed.VALUE_SIZE);
        }
        return new TypedArray(this, null, numbers, null);
    }

    public boolean getBoolean(int id) {
        int[] value = Values.find(id, null);
        if (!Values.isColor(value[0])) {
            throw wrong(id, value[0]);
        }
        return value[1] != 0;
    }

    public int getInteger(int id) {
        int[] value = Values.find(id, null);
        if (!Values.isColor(value[0])) {
            throw wrong(id, value[0]);
        }
        return value[1];
    }

    public float getFloat(int id) {
        int[] value = Values.find(id, null);
        if (value[0] != TypedValue.TYPE_FLOAT) {
            throw wrong(id, value[0]);
        }
        return Float.intBitsToFloat(value[1]);
    }

    public float getDimension(int id) {
        int[] value = Values.find(id, null);
        if (value[0] != TypedValue.TYPE_DIMENSION) {
            throw wrong(id, value[0]);
        }
        return TypedValue.complexToDimension(value[1], metrics);
    }

    public int getDimensionPixelOffset(int id) {
        return (int) getDimension(id);
    }

    public int getDimensionPixelSize(int id) {
        int[] value = Values.find(id, null);
        if (value[0] != TypedValue.TYPE_DIMENSION) {
            throw wrong(id, value[0]);
        }
        return TypedValue.complexToDimensionPixelSize(value[1], metrics);
    }

    public float getFraction(int id, int base, int parentBase) {
        int[] value = Values.find(id, null);
        if (value[0] != TypedValue.TYPE_FRACTION) {
            throw wrong(id, value[0]);
        }
        return TypedValue.complexToFraction(value[1], base, parentBase);
    }

    public int getColor(int id) {
        return getColor(id, null);
    }

    public int getColor(int id, Theme theme) {
        int[] value = Values.find(id, theme);
        if (Values.isColor(value[0])) {
            return value[1];
        }
        ColorStateList list = loadColors(value, theme);
        if (list == null) {
            throw wrong(id, value[0]);
        }
        return list.getDefaultColor();
    }

    public ColorStateList getColorStateList(int id) {
        return getColorStateList(id, null);
    }

    public ColorStateList getColorStateList(int id, Theme theme) {
        int[] value = Values.find(id, theme);
        return Values.isColor(value[0]) ? ColorStateList.valueOf(value[1]) : loadColors(value, theme);
    }

    ColorStateList loadColors(int[] value, Theme theme) {
        String name = Values.text(value, 0, null);
        XmlFile file = name == null || !name.endsWith(".xml") ? null : XmlFile.open(value[Packed.SOURCE], name);
        if (file == null) {
            return null;
        }
        try {
            return ColorStateList.createFromXml(this, file, theme);
        } catch (IOException | XmlPullParserException error) {
            throw new NotFoundException("Can't load colors from " + name, error);
        }
    }

    public void getValue(int id, TypedValue result, boolean resolves) {
        Values.fill(result, Values.find(id, null), 0, null);
        if (result.resourceId == 0) {
            result.resourceId = id;
        }
    }

    public void getValue(String name, TypedValue result, boolean resolves) {
        getValue(getIdentifier(name, "string", null), result, resolves);
    }

    public void getValueForDensity(int id, int density, TypedValue result, boolean resolves) {
        getValue(id, result, resolves);
    }

    // Files.

    public Drawable getDrawable(int id) {
        return getDrawable(id, null);
    }

    public Drawable getDrawable(int id, Theme theme) {
        Drawable result = loadDrawable(Values.find(id, theme), theme, null);
        if (result == null) {
            throw new NotFoundException("Drawable resource ID #0x" + Integer.toHexString(id));
        }
        return result;
    }

    public Drawable getDrawableForDensity(int id, int density) {
        return getDrawable(id);
    }

    public Drawable getDrawableForDensity(int id, int density, Theme theme) {
        return getDrawable(id, theme);
    }

    Drawable loadDrawable(int[] value, Theme theme, XmlFile inside) {
        if (Values.isColor(value[0])) {
            return new ColorDrawable(value[1]);
        }
        String name = value[0] == TypedValue.TYPE_STRING ? Values.text(value, 0, inside) : null;
        if (name == null) {
            return null;
        }
        int source = value[Packed.SOURCE];
        if (name.endsWith(".xml")) {
            XmlFile file = XmlFile.open(source, name);
            if (file == null) {
                throw new NotFoundException("File " + name);
            }
            if (name.startsWith("res/color")) {
                return new ColorDrawable(loadColors(value, theme).getDefaultColor());
            }
            try {
                return Drawable.createFromXml(this, file, theme);
            } catch (IOException | XmlPullParserException error) {
                throw new NotFoundException("File " + name + " from drawable resource", error);
            }
        }
        String key = source + name;
        synchronized (PICTURES) {
            WeakReference<Bitmap> known = PICTURES.get(key);
            Bitmap bitmap = known == null ? null : known.get();
            if (bitmap == null || bitmap.isRecycled()) {
                byte[] data = Packed.file(source, name);
                if (data == null) {
                    return null;
                }
                BitmapFactory.Options options = new BitmapFactory.Options();
                int density = value[Packed.DENSITY];
                options.inDensity = density == 0 ? 160 : density >= 0xFFFE ? 0 : density;
                options.inTargetDensity = metrics.densityDpi;
                byte[] patch = name.endsWith(".9.png") ? android.graphics.NinePatch.find(data) : null;
                options.inScaled = patch == null;
                bitmap = BitmapFactory.decodeByteArray(data, 0, data.length, options);
                if (bitmap == null) {
                    android.util.Log.w("Resources", name + " has a kind that can't be shown yet");
                    bitmap = Bitmap.createBitmap(1, 1, Bitmap.Config.ARGB_8888);
                }
                if (patch != null) {
                    float scale = options.inDensity == 0 ? 1 : metrics.densityDpi / (float) options.inDensity;
                    return new android.graphics.drawable.NinePatchDrawable(bitmap, patch, scale);
                }
                PICTURES.put(key, new WeakReference<>(bitmap));
            }
            return new BitmapDrawable(this, bitmap);
        }
    }

    private XmlResourceParser openXml(int id) {
        int[] value = Values.find(id, null);
        XmlFile file = value[0] == TypedValue.TYPE_STRING ? XmlFile.open(value[Packed.SOURCE], Values.text(value, 0,
                null)) : null;
        if (file == null) {
            throw wrong(id, value[0]);
        }
        return file;
    }

    public XmlResourceParser getLayout(int id) {
        return openXml(id);
    }

    public XmlResourceParser getAnimation(int id) {
        return openXml(id);
    }

    public XmlResourceParser getXml(int id) {
        return openXml(id);
    }

    public android.graphics.Typeface getFont(int id) {
        return android.graphics.Typeface.create(getResourceEntryName(id), 0);
    }

    public InputStream openRawResource(int id) {
        return openRawResource(id, new TypedValue());
    }

    public InputStream openRawResource(int id, TypedValue value) {
        getValue(id, value, true);
        byte[] data = Packed.file(value.assetCookie, String.valueOf(value.string));
        if (data == null) {
            throw new NotFoundException("File " + value.string);
        }
        return new ByteArrayInputStream(data);
    }

    public AssetFileDescriptor openRawResourceFd(int id) {
        TypedValue value = new TypedValue();
        getValue(id, value, true);
        return new AssetFileDescriptor(Packed.file(value.assetCookie, String.valueOf(value.string)));
    }

    // Names.

    public int getIdentifier(String name, String kind, String owner) {
        int colon = name.indexOf(':');
        if (colon >= 0) {
            owner = name.substring(0, colon);
            name = name.substring(colon + 1);
        }
        int slash = name.indexOf('/');
        if (slash >= 0) {
            kind = name.substring(0, slash);
            name = name.substring(slash + 1);
        }
        return kind == null || owner == null ? 0 : Packed.find(owner, kind, name);
    }

    public String getResourceName(int id) {
        String name = Packed.name(id);
        if (name == null) {
            throw new NotFoundException("Unable to find resource ID #0x" + Integer.toHexString(id));
        }
        return name;
    }

    public String getResourcePackageName(int id) {
        String name = getResourceName(id);
        return name.substring(0, name.indexOf(':'));
    }

    public String getResourceTypeName(int id) {
        String name = getResourceName(id);
        return name.substring(name.indexOf(':') + 1, name.indexOf('/'));
    }

    public String getResourceEntryName(int id) {
        String name = getResourceName(id);
        return name.substring(name.indexOf('/') + 1);
    }

    // Attributes and themes.

    public TypedArray obtainAttributes(AttributeSet set, int[] attributes) {
        return obtain(null, set, attributes);
    }

    /** The values of an element, with or without a theme. */
    public TypedArray obtain(Theme theme, AttributeSet set, int[] attributes) {
        return obtain(theme, set, attributes, 0, 0);
    }

    TypedArray obtain(Theme theme, AttributeSet set, int[] attributes, int fromTheme, int fallback) {
        XmlFile file = set instanceof XmlFile ? (XmlFile) set : null;
        int place = file == null ? -1 : file.place();
        int[] events = place < 0 ? null : file.events();
        int style = place < 0 ? -1 : file.styleAttribute();
        int[] numbers = Packed.styled(theme == null ? null : theme.numbers(), events, place, style, attributes,
                fromTheme, fallback);
        return new TypedArray(this, theme, numbers, file);
    }

    public final Theme newTheme() {
        return new Theme();
    }

    public final void flushLayoutCache() {
    }

    public final void finishPreloading() {
    }

    public final class Theme {
        /** Four for each attribute: its number, a kind, a value and a source. */
        private int[] numbers = new int[0];

        public int[] numbers() {
            return numbers;
        }

        public int[] numbers(Theme theme) {
            return theme.numbers;
        }

        public void applyStyle(int style, boolean isStrong) {
            numbers = Packed.addStyle(numbers, style, isStrong);
        }

        public void setTo(Theme other) {
            numbers = other.numbers;
        }

        public void rebase() {
        }

        public TypedArray obtainStyledAttributes(int[] attributes) {
            return obtainStyledAttributes(null, attributes, 0, 0);
        }

        public TypedArray obtainStyledAttributes(int style, int[] attributes) {
            return obtainStyledAttributes(null, attributes, 0, style);
        }

        public TypedArray obtainStyledAttributes(AttributeSet set, int[] attributes, int fromTheme, int fallback) {
            return obtain(this, set, attributes, fromTheme, fallback);
        }

        public boolean resolveAttribute(int attribute, TypedValue result, boolean resolves) {
            int[] value = Packed.attribute(numbers, attribute);
            if (value == null) {
                return false;
            }
            Values.fill(result, value, 0, null);
            return result.type != TypedValue.TYPE_NULL || result.data == TypedValue.DATA_NULL_EMPTY;
        }

        public Drawable getDrawable(int id) {
            return Resources.this.getDrawable(id, this);
        }

        public Resources getResources() {
            return Resources.this;
        }

        public int getChangingConfigurations() {
            return 0;
        }
    }
}

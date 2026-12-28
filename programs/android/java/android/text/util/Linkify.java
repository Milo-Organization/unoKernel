package android.text.util;

import android.text.SpannableString;
import android.text.Spannable;
import android.text.Spanned;
import android.text.method.LinkMovementMethod;
import android.text.style.URLSpan;
import android.util.Patterns;
import android.widget.TextView;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

public class Linkify {
    public static final int WEB_URLS = 1;
    public static final int EMAIL_ADDRESSES = 2;
    public static final int PHONE_NUMBERS = 4;
    public static final int MAP_ADDRESSES = 8;
    public static final int ALL = 15;

    public static final boolean addLinks(Spannable text, int mask) {
        boolean result = false;
        if ((mask & EMAIL_ADDRESSES) != 0) {
            result |= addLinks(text, Patterns.EMAIL_ADDRESS, "mailto:");
        }
        if ((mask & WEB_URLS) != 0) {
            result |= addLinks(text, Patterns.WEB_URL, "https://");
        }
        if ((mask & PHONE_NUMBERS) != 0) {
            result |= addLinks(text, Patterns.PHONE, "tel:");
        }
        return result;
    }

    public static final boolean addLinks(TextView view, int mask) {
        SpannableString text = SpannableString.valueOf(view.getText());
        if (!addLinks(text, mask)) {
            return false;
        }
        view.setMovementMethod(LinkMovementMethod.getInstance());
        view.setText(text);
        return true;
    }

    public static final boolean addLinks(Spannable text, Pattern pattern, String scheme) {
        Matcher matcher = pattern.matcher(text.toString());
        boolean result = false;
        while (matcher.find()) {
            int start = matcher.start();
            int end = matcher.end();
            if (start == end || text.getSpans(start, end, URLSpan.class).length > 0) {
                continue;
            }
            String found = matcher.group();
            boolean isWhole = found.indexOf("://") > 0 || scheme == null;
            text.setSpan(new URLSpan(isWhole ? found : scheme + found), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
            result = true;
        }
        return result;
    }
}

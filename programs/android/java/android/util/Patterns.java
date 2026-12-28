package android.util;

import java.util.regex.Pattern;

public class Patterns {
    public static final Pattern EMAIL_ADDRESS = Pattern.compile(
            "[a-zA-Z0-9+._%\\-]{1,256}@[a-zA-Z0-9][a-zA-Z0-9\\-]{0,64}(\\.[a-zA-Z0-9][a-zA-Z0-9\\-]{0,25})+");
    public static final Pattern WEB_URL = Pattern.compile(
            "((?i:http|https)://)?([a-zA-Z0-9\\-]+\\.)+[a-zA-Z]{2,24}(:\\d{1,5})?(/[a-zA-Z0-9/?&=;:@,.%#~*+_!'()\\-]*)?");
    public static final Pattern IP_ADDRESS = Pattern.compile("(\\d{1,3}\\.){3}\\d{1,3}");
    public static final Pattern PHONE = Pattern.compile("(\\+[0-9]+[\\- .]*)?(\\([0-9]+\\)[\\- .]*)?([0-9][0-9\\- .]+[0-9])");
    public static final Pattern DOMAIN_NAME = Pattern.compile("([a-zA-Z0-9\\-]+\\.)+[a-zA-Z]{2,24}");

    private Patterns() {
    }
}

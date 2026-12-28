package android.text;

public class TextDirectionHeuristics {
    private static final class Simple implements TextDirectionHeuristic {
        private final boolean looks;
        private final boolean fallback;

        Simple(boolean looks, boolean fallback) {
            this.looks = looks;
            this.fallback = fallback;
        }

        @Override
        public boolean isRtl(char[] text, int start, int count) {
            return isRtl(new String(text, start, count), 0, count);
        }

        @Override
        public boolean isRtl(CharSequence text, int start, int count) {
            for (int i = start; looks && i < start + count; i++) {
                char letter = text.charAt(i);
                if (letter >= 0x590 && letter < 0x900 || letter >= 0xFB1D && letter < 0xFDFE || letter >= 0xFE70
                        && letter < 0xFEFF) {
                    return true;
                }
                if (Character.isLetter(letter)) {
                    return false;
                }
            }
            return fallback;
        }
    }

    public static final TextDirectionHeuristic LTR = new Simple(false, false);
    public static final TextDirectionHeuristic RTL = new Simple(false, true);
    public static final TextDirectionHeuristic FIRSTSTRONG_LTR = new Simple(true, false);
    public static final TextDirectionHeuristic FIRSTSTRONG_RTL = new Simple(true, true);
    public static final TextDirectionHeuristic ANYRTL_LTR = new Simple(true, false);
    public static final TextDirectionHeuristic LOCALE = new Simple(false, false);
}

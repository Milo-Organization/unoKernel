package android.text;

public interface InputFilter {
    CharSequence filter(CharSequence text, int start, int end, Spanned old, int from, int to);

    class AllCaps implements InputFilter {
        @Override
        public CharSequence filter(CharSequence text, int start, int end, Spanned old, int from, int to) {
            String part = text.subSequence(start, end).toString();
            String upper = part.toUpperCase();
            return upper.equals(part) ? null : upper;
        }
    }

    class LengthFilter implements InputFilter {
        private final int most;

        public LengthFilter(int most) {
            this.most = most;
        }

        @Override
        public CharSequence filter(CharSequence text, int start, int end, Spanned old, int from, int to) {
            int room = most - (old.length() - (to - from));
            return room <= 0 ? "" : room >= end - start ? null : text.subSequence(start, start + room);
        }

        public int getMax() {
            return most;
        }
    }
}

package android.text;

public class StaticLayout extends Layout {
    public StaticLayout(CharSequence text, TextPaint paint, int width, Alignment alignment, float multiplier,
            float add, boolean withPadding) {
        super(text, paint, width, alignment, multiplier, add);
    }

    public StaticLayout(CharSequence text, int start, int end, TextPaint paint, int width, Alignment alignment,
            float multiplier, float add, boolean withPadding) {
        super(text.subSequence(start, end), paint, width, alignment, multiplier, add);
    }

    public StaticLayout(CharSequence text, int start, int end, TextPaint paint, int width, Alignment alignment,
            float multiplier, float add, boolean withPadding, TextUtils.TruncateAt ellipsize, int ellipsizedWidth) {
        super(text.subSequence(start, end), paint, width, alignment, multiplier, add, ellipsize, ellipsizedWidth,
                Integer.MAX_VALUE, null);
    }

    private StaticLayout(Builder builder) {
        super(builder.text, builder.paint, builder.width, builder.alignment, builder.multiplier, builder.add,
                builder.ellipsize, builder.ellipsizedWidth, builder.mostLines, builder.direction);
    }

    public static final class Builder {
        private CharSequence text;
        private TextPaint paint;
        private int width;
        private Alignment alignment = Alignment.ALIGN_NORMAL;
        private float multiplier = 1;
        private float add;
        private TextUtils.TruncateAt ellipsize;
        private int ellipsizedWidth;
        private int mostLines = Integer.MAX_VALUE;
        private TextDirectionHeuristic direction;

        public static Builder obtain(CharSequence text, int start, int end, TextPaint paint, int width) {
            Builder builder = new Builder();
            builder.text = start == 0 && end == text.length() ? text : text.subSequence(start, end);
            builder.paint = paint;
            builder.width = width;
            builder.ellipsizedWidth = width;
            return builder;
        }

        public Builder setText(CharSequence text) {
            this.text = text;
            return this;
        }

        public Builder setAlignment(Alignment alignment) {
            this.alignment = alignment;
            return this;
        }

        public Builder setTextDirection(TextDirectionHeuristic direction) {
            this.direction = direction;
            return this;
        }

        public Builder setLineSpacing(float add, float multiplier) {
            this.add = add;
            this.multiplier = multiplier;
            return this;
        }

        public Builder setIncludePad(boolean withPadding) {
            return this;
        }

        public Builder setUseLineSpacingFromFallbacks(boolean isOn) {
            return this;
        }

        public Builder setEllipsize(TextUtils.TruncateAt ellipsize) {
            this.ellipsize = ellipsize;
            return this;
        }

        public Builder setEllipsizedWidth(int width) {
            ellipsizedWidth = width;
            return this;
        }

        public Builder setMaxLines(int count) {
            mostLines = Math.max(1, count);
            return this;
        }

        public Builder setBreakStrategy(int strategy) {
            return this;
        }

        public Builder setHyphenationFrequency(int frequency) {
            return this;
        }

        public Builder setJustificationMode(int mode) {
            return this;
        }

        public Builder setIndents(int[] left, int[] right) {
            return this;
        }

        public StaticLayout build() {
            return new StaticLayout(this);
        }
    }
}

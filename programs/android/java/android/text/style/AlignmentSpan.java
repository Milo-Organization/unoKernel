package android.text.style;

import android.text.Layout;

public interface AlignmentSpan extends ParagraphStyle {
    Layout.Alignment getAlignment();

    class Standard implements AlignmentSpan {
        private final Layout.Alignment alignment;

        public Standard(Layout.Alignment alignment) {
            this.alignment = alignment;
        }

        @Override
        public Layout.Alignment getAlignment() {
            return alignment;
        }
    }
}

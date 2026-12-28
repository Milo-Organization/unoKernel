package android.text.style;

import android.graphics.Paint;
import android.text.TextPaint;

public interface LineHeightSpan extends ParagraphStyle {
    void chooseHeight(CharSequence text, int start, int end, int spanTop, int height, Paint.FontMetricsInt metrics);

    interface WithDensity extends LineHeightSpan {
        void chooseHeight(CharSequence text, int start, int end, int spanTop, int height,
                Paint.FontMetricsInt metrics, TextPaint paint);
    }

    class Standard implements LineHeightSpan {
        private final int height;

        public Standard(int height) {
            this.height = height;
        }

        public int getHeight() {
            return height;
        }

        @Override
        public void chooseHeight(CharSequence text, int start, int end, int spanTop, int y,
                Paint.FontMetricsInt metrics) {
            int old = metrics.descent - metrics.ascent;
            if (old > 0) {
                metrics.descent = Math.round(metrics.descent * height / (float) old);
                metrics.ascent = metrics.descent - height;
            }
        }
    }
}

package android.graphics;

/** Keeps what gets drawn as pixels. */
public class Picture {
    private Bitmap bitmap;
    private int width;
    private int height;

    public Canvas beginRecording(int width, int height) {
        this.width = width;
        this.height = height;
        bitmap = Bitmap.createBitmap(Math.max(1, width), Math.max(1, height), Bitmap.Config.ARGB_8888);
        return new Canvas(bitmap);
    }

    public void endRecording() {
    }

    public int getWidth() {
        return width;
    }

    public int getHeight() {
        return height;
    }

    public void draw(Canvas canvas) {
        if (bitmap != null) {
            canvas.drawBitmap(bitmap, 0, 0, null);
        }
    }
}

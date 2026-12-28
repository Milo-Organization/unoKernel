package android.view;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.util.AttributeSet;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.locks.ReentrantLock;

/** A view that another thread may draw, as many games do. */
public class SurfaceView extends View {
    private final class Holder implements SurfaceHolder {
        private final List<Callback> callbacks = new ArrayList<>();
        private int width = -1;
        private int height = -1;

        @Override
        public void addCallback(Callback callback) {
            synchronized (callbacks) {
                if (!callbacks.contains(callback)) {
                    callbacks.add(callback);
                }
            }
        }

        @Override
        public void removeCallback(Callback callback) {
            synchronized (callbacks) {
                callbacks.remove(callback);
            }
        }

        List<Callback> callbacks() {
            synchronized (callbacks) {
                return new ArrayList<>(callbacks);
            }
        }

        @Override
        public boolean isCreating() {
            return false;
        }

        @Override
        public void setType(int type) {
        }

        @Override
        public void setFixedSize(int width, int height) {
            this.width = width;
            this.height = height;
            post(SurfaceView.this::update);
        }

        @Override
        public void setSizeFromLayout() {
            setFixedSize(-1, -1);
        }

        @Override
        public void setFormat(int format) {
        }

        @Override
        public void setKeepScreenOn(boolean isOn) {
        }

        @Override
        public Canvas lockCanvas() {
            lock.lock();
            if (picture == null) {
                lock.unlock();
                return null;
            }
            return new Canvas(picture);
        }

        @Override
        public Canvas lockCanvas(Rect area) {
            Canvas canvas = lockCanvas();
            if (canvas != null && area != null) {
                canvas.clipRect(area);
            }
            return canvas;
        }

        @Override
        public void unlockCanvasAndPost(Canvas canvas) {
            picture.change();
            lock.unlock();
            postInvalidate();
        }

        @Override
        public Rect getSurfaceFrame() {
            return picture == null ? new Rect() : new Rect(0, 0, picture.getWidth(), picture.getHeight());
        }

        @Override
        public Surface getSurface() {
            return new Surface();
        }
    }

    private final ReentrantLock lock = new ReentrantLock();
    private final Holder holder = new Holder();
    private Bitmap picture;

    public SurfaceView(Context context) {
        this(context, null);
    }

    public SurfaceView(Context context, AttributeSet attributes) {
        this(context, attributes, 0);
    }

    public SurfaceView(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public SurfaceView(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
    }

    public SurfaceHolder getHolder() {
        return holder;
    }

    public void setZOrderOnTop(boolean isOn) {
    }

    public void setZOrderMediaOverlay(boolean isOn) {
    }

    public void setSecure(boolean isOn) {
    }

    private void update() {
        boolean isNeeded = isAttachedToWindow() && getWindowVisibility() == VISIBLE && getVisibility() == VISIBLE
                && getWidth() > 0 && getHeight() > 0;
        int width = holder.width > 0 ? holder.width : getWidth();
        int height = holder.height > 0 ? holder.height : getHeight();
        if (!isNeeded) {
            destroy();
            return;
        }
        boolean isNew = picture == null;
        if (!isNew && picture.getWidth() == width && picture.getHeight() == height) {
            return;
        }
        lock.lock();
        picture = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888);
        picture.eraseColor(0xFF000000);
        lock.unlock();
        for (SurfaceHolder.Callback callback : holder.callbacks()) {
            if (isNew) {
                callback.surfaceCreated(holder);
            }
            callback.surfaceChanged(holder, PixelFormat.RGBA_8888, width, height);
            if (callback instanceof SurfaceHolder.Callback2) {
                ((SurfaceHolder.Callback2) callback).surfaceRedrawNeeded(holder);
            }
        }
    }

    private void destroy() {
        if (picture != null) {
            for (SurfaceHolder.Callback callback : holder.callbacks()) {
                callback.surfaceDestroyed(holder);
            }
            lock.lock();
            picture = null;
            lock.unlock();
        }
    }

    @Override
    protected void onLayout(boolean isChanged, int left, int top, int right, int bottom) {
        post(this::update);
    }

    @Override
    protected void onWindowVisibilityChanged(int visibility) {
        super.onWindowVisibilityChanged(visibility);
        if (visibility == VISIBLE) {
            post(this::update);
        } else {
            destroy();
        }
    }

    @Override
    public void setVisibility(int visibility) {
        super.setVisibility(visibility);
        post(this::update);
    }

    @Override
    public void draw(Canvas canvas) {
        Bitmap now = picture;
        if (now != null) {
            canvas.drawBitmap(now, null, new Rect(0, 0, getWidth(), getHeight()), new Paint(
                    Paint.FILTER_BITMAP_FLAG));
        }
        super.draw(canvas);
    }
}

package android.app;

import android.net.Uri;
import java.util.Objects;

/** A kind of messages, which the user could turn off. */
public final class NotificationChannel {
    public static final String DEFAULT_CHANNEL_ID = "miscellaneous";
    private final String id;
    private CharSequence name;
    private int importance;
    private String description;
    private String group;
    private Uri sound;
    private long[] vibration;
    private int light;
    private int visibility = -1000;
    private boolean hasBadge = true;
    private boolean hasLights;
    private boolean vibrates;
    private boolean canBubble;

    public NotificationChannel(String id, CharSequence name, int importance) {
        this.id = id;
        this.name = name;
        this.importance = importance;
    }

    public String getId() {
        return id;
    }

    public CharSequence getName() {
        return name;
    }

    public void setName(CharSequence name) {
        this.name = name;
    }

    public int getImportance() {
        return importance;
    }

    public void setImportance(int importance) {
        this.importance = importance;
    }

    public String getDescription() {
        return description;
    }

    public void setDescription(String description) {
        this.description = description;
    }

    public String getGroup() {
        return group;
    }

    public void setGroup(String group) {
        this.group = group;
    }

    public Uri getSound() {
        return sound;
    }

    public long[] getVibrationPattern() {
        return vibration;
    }

    public void setVibrationPattern(long[] pattern) {
        vibration = pattern;
        vibrates = pattern != null && pattern.length > 0;
    }

    public void enableVibration(boolean isOn) {
        vibrates = isOn;
    }

    public boolean shouldVibrate() {
        return vibrates;
    }

    public void enableLights(boolean isOn) {
        hasLights = isOn;
    }

    public boolean shouldShowLights() {
        return hasLights;
    }

    public int getLightColor() {
        return light;
    }

    public void setLightColor(int color) {
        light = color;
    }

    public int getLockscreenVisibility() {
        return visibility;
    }

    public void setLockscreenVisibility(int visibility) {
        this.visibility = visibility;
    }

    public boolean canShowBadge() {
        return hasBadge;
    }

    public void setShowBadge(boolean isOn) {
        hasBadge = isOn;
    }

    public boolean canBubble() {
        return canBubble;
    }

    public void setAllowBubbles(boolean isOn) {
        canBubble = isOn;
    }

    public boolean canBypassDnd() {
        return false;
    }

    public void setBypassDnd(boolean isOn) {
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof NotificationChannel && ((NotificationChannel) other).id.equals(id);
    }

    @Override
    public int hashCode() {
        return Objects.hashCode(id);
    }

    @Override
    public String toString() {
        return "NotificationChannel{" + id + ", " + name + "}";
    }
}

package android.app;

import java.util.ArrayList;
import java.util.List;

public final class NotificationChannelGroup {
    private final String id;
    private final CharSequence name;
    private String description;

    public NotificationChannelGroup(String id, CharSequence name) {
        this.id = id;
        this.name = name;
    }

    public String getId() {
        return id;
    }

    public CharSequence getName() {
        return name;
    }

    public String getDescription() {
        return description;
    }

    public void setDescription(String description) {
        this.description = description;
    }

    public boolean isBlocked() {
        return false;
    }

    public List<NotificationChannel> getChannels() {
        return new ArrayList<>();
    }
}

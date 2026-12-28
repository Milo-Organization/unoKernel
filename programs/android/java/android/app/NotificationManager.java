package android.app;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/** Shows what apps have to say. Here that is a short message in the window of the app. */
public class NotificationManager {
    public static final String ACTION_APP_BLOCK_STATE_CHANGED = "android.app.action.APP_BLOCK_STATE_CHANGED";
    public static final String ACTION_AUTOMATIC_ZEN_RULE = "android.app.action.AUTOMATIC_ZEN_RULE";
    public static final String ACTION_AUTOMATIC_ZEN_RULE_STATUS_CHANGED = "android.app.action.AUTOMATIC_ZEN_RULE_STATUS_CHANGED";
    public static final String ACTION_CONSOLIDATED_NOTIFICATION_POLICY_CHANGED = "android.app.action.CONSOLIDATED_NOTIFICATION_POLICY_CHANGED";
    public static final String ACTION_INTERRUPTION_FILTER_CHANGED = "android.app.action.INTERRUPTION_FILTER_CHANGED";
    public static final String ACTION_NOTIFICATION_CHANNEL_BLOCK_STATE_CHANGED = "android.app.action.NOTIFICATION_CHANNEL_BLOCK_STATE_CHANGED";
    public static final String ACTION_NOTIFICATION_CHANNEL_GROUP_BLOCK_STATE_CHANGED = "android.app.action.NOTIFICATION_CHANNEL_GROUP_BLOCK_STATE_CHANGED";
    public static final String ACTION_NOTIFICATION_POLICY_ACCESS_GRANTED_CHANGED = "android.app.action.NOTIFICATION_POLICY_ACCESS_GRANTED_CHANGED";
    public static final String ACTION_NOTIFICATION_POLICY_CHANGED = "android.app.action.NOTIFICATION_POLICY_CHANGED";
    public static final String EXTRA_AUTOMATIC_RULE_ID = "android.app.extra.AUTOMATIC_RULE_ID";
    public static final String EXTRA_AUTOMATIC_ZEN_RULE_ID = "android.app.extra.AUTOMATIC_ZEN_RULE_ID";
    public static final String EXTRA_AUTOMATIC_ZEN_RULE_STATUS = "android.app.extra.AUTOMATIC_ZEN_RULE_STATUS";
    public static final String EXTRA_BLOCKED_STATE = "android.app.extra.BLOCKED_STATE";
    public static final String EXTRA_NOTIFICATION_CHANNEL_GROUP_ID = "android.app.extra.NOTIFICATION_CHANNEL_GROUP_ID";
    public static final String EXTRA_NOTIFICATION_CHANNEL_ID = "android.app.extra.NOTIFICATION_CHANNEL_ID";
    public static final String EXTRA_NOTIFICATION_POLICY = "android.app.extra.NOTIFICATION_POLICY";
    public static final int IMPORTANCE_DEFAULT = 3;
    public static final int IMPORTANCE_HIGH = 4;
    public static final int IMPORTANCE_LOW = 2;
    public static final int IMPORTANCE_MAX = 5;
    public static final int IMPORTANCE_MIN = 1;
    public static final int IMPORTANCE_NONE = 0;
    public static final int IMPORTANCE_UNSPECIFIED = -1000;
    public static final int INTERRUPTION_FILTER_ALARMS = 4;
    public static final int INTERRUPTION_FILTER_ALL = 1;
    public static final int INTERRUPTION_FILTER_NONE = 3;
    public static final int INTERRUPTION_FILTER_PRIORITY = 2;
    public static final int INTERRUPTION_FILTER_UNKNOWN = 0;
    private static final Map<String, Notification> SHOWN = new TreeMap<>();
    private static final Map<String, NotificationChannel> CHANNELS = new TreeMap<>();
    private static final Map<String, NotificationChannelGroup> GROUPS = new TreeMap<>();

    public NotificationManager() {
    }

    private static String key(String tag, int id) {
        return (tag == null ? "" : tag) + "/" + id;
    }

    public void notify(int id, Notification notification) {
        notify(null, id, notification);
    }

    public synchronized void notify(String tag, int id, Notification notification) {
        boolean isNew = SHOWN.put(key(tag, id), notification) == null;
        boolean isQuiet = (notification.flags & (Notification.FLAG_ONGOING_EVENT
                | Notification.FLAG_FOREGROUND_SERVICE)) != 0;
        NotificationChannel channel = CHANNELS.get(String.valueOf(notification.getChannelId()));
        isQuiet |= channel != null && channel.getImportance() < IMPORTANCE_LOW;
        if (!isNew || isQuiet) {
            return;
        }
        CharSequence title = notification.extras.getCharSequence(Notification.EXTRA_TITLE);
        CharSequence text = notification.extras.getCharSequence(Notification.EXTRA_TEXT);
        String both = (title == null ? "" : title) + (title == null || text == null ? "" : "\n") + (text == null ? ""
                : text);
        if (!both.isEmpty()) {
            uno.App.say(both);
        }
    }

    public void cancel(int id) {
        cancel(null, id);
    }

    public synchronized void cancel(String tag, int id) {
        SHOWN.remove(key(tag, id));
    }

    public synchronized void cancelAll() {
        SHOWN.clear();
    }

    public boolean areNotificationsEnabled() {
        return true;
    }

    public boolean areNotificationsPaused() {
        return false;
    }

    public boolean areBubblesAllowed() {
        return false;
    }

    public boolean canUseFullScreenIntent() {
        return false;
    }

    public boolean isNotificationPolicyAccessGranted() {
        return false;
    }

    public int getImportance() {
        return IMPORTANCE_DEFAULT;
    }

    public final int getCurrentInterruptionFilter() {
        return INTERRUPTION_FILTER_ALL;
    }

    public synchronized void createNotificationChannel(NotificationChannel channel) {
        CHANNELS.put(channel.getId(), channel);
    }

    public void createNotificationChannels(List<NotificationChannel> channels) {
        for (NotificationChannel channel : channels) {
            createNotificationChannel(channel);
        }
    }

    public synchronized void deleteNotificationChannel(String id) {
        CHANNELS.remove(id);
    }

    public synchronized NotificationChannel getNotificationChannel(String id) {
        return CHANNELS.get(id);
    }

    public synchronized List<NotificationChannel> getNotificationChannels() {
        return new ArrayList<>(CHANNELS.values());
    }

    public synchronized void createNotificationChannelGroup(NotificationChannelGroup group) {
        GROUPS.put(group.getId(), group);
    }

    public void createNotificationChannelGroups(List<NotificationChannelGroup> groups) {
        for (NotificationChannelGroup group : groups) {
            createNotificationChannelGroup(group);
        }
    }

    public synchronized void deleteNotificationChannelGroup(String id) {
        GROUPS.remove(id);
    }

    public synchronized NotificationChannelGroup getNotificationChannelGroup(String id) {
        return GROUPS.get(id);
    }

    public synchronized List<NotificationChannelGroup> getNotificationChannelGroups() {
        return new ArrayList<>(GROUPS.values());
    }
}

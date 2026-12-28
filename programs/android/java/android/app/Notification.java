package android.app;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.drawable.Icon;
import android.net.Uri;
import android.os.Bundle;
import java.util.ArrayList;
import java.util.List;

/** Something that an app wants to tell. */
public class Notification {
    public static final int BADGE_ICON_LARGE = 2;
    public static final int BADGE_ICON_NONE = 0;
    public static final int BADGE_ICON_SMALL = 1;
    public static final String CATEGORY_ALARM = "alarm";
    public static final String CATEGORY_CALL = "call";
    public static final String CATEGORY_EMAIL = "email";
    public static final String CATEGORY_ERROR = "err";
    public static final String CATEGORY_EVENT = "event";
    public static final String CATEGORY_LOCATION_SHARING = "location_sharing";
    public static final String CATEGORY_MESSAGE = "msg";
    public static final String CATEGORY_MISSED_CALL = "missed_call";
    public static final String CATEGORY_NAVIGATION = "navigation";
    public static final String CATEGORY_PROGRESS = "progress";
    public static final String CATEGORY_PROMO = "promo";
    public static final String CATEGORY_RECOMMENDATION = "recommendation";
    public static final String CATEGORY_REMINDER = "reminder";
    public static final String CATEGORY_SERVICE = "service";
    public static final String CATEGORY_SOCIAL = "social";
    public static final String CATEGORY_STATUS = "status";
    public static final String CATEGORY_STOPWATCH = "stopwatch";
    public static final String CATEGORY_SYSTEM = "sys";
    public static final String CATEGORY_TRANSPORT = "transport";
    public static final String CATEGORY_VOICEMAIL = "voicemail";
    public static final String CATEGORY_WORKOUT = "workout";
    public static final int COLOR_DEFAULT = 0;
    public static final int DEFAULT_ALL = -1;
    public static final int DEFAULT_LIGHTS = 4;
    public static final int DEFAULT_SOUND = 1;
    public static final int DEFAULT_VIBRATE = 2;
    public static final String EXTRA_ANSWER_COLOR = "android.answerColor";
    public static final String EXTRA_ANSWER_INTENT = "android.answerIntent";
    public static final String EXTRA_AUDIO_CONTENTS_URI = "android.audioContents";
    public static final String EXTRA_BACKGROUND_IMAGE_URI = "android.backgroundImageUri";
    public static final String EXTRA_BIG_TEXT = "android.bigText";
    public static final String EXTRA_CALL_IS_VIDEO = "android.callIsVideo";
    public static final String EXTRA_CALL_PERSON = "android.callPerson";
    public static final String EXTRA_CALL_TYPE = "android.callType";
    public static final String EXTRA_CHANNEL_GROUP_ID = "android.intent.extra.CHANNEL_GROUP_ID";
    public static final String EXTRA_CHANNEL_ID = "android.intent.extra.CHANNEL_ID";
    public static final String EXTRA_CHRONOMETER_COUNT_DOWN = "android.chronometerCountDown";
    public static final String EXTRA_COLORIZED = "android.colorized";
    public static final String EXTRA_COMPACT_ACTIONS = "android.compactActions";
    public static final String EXTRA_CONVERSATION_TITLE = "android.conversationTitle";
    public static final String EXTRA_DECLINE_COLOR = "android.declineColor";
    public static final String EXTRA_DECLINE_INTENT = "android.declineIntent";
    public static final String EXTRA_HANG_UP_INTENT = "android.hangUpIntent";
    public static final String EXTRA_HISTORIC_MESSAGES = "android.messages.historic";
    public static final String EXTRA_INFO_TEXT = "android.infoText";
    public static final String EXTRA_IS_GROUP_CONVERSATION = "android.isGroupConversation";
    public static final String EXTRA_LARGE_ICON = "android.largeIcon";
    public static final String EXTRA_LARGE_ICON_BIG = "android.largeIcon.big";
    public static final String EXTRA_MEDIA_SESSION = "android.mediaSession";
    public static final String EXTRA_MESSAGES = "android.messages";
    public static final String EXTRA_MESSAGING_PERSON = "android.messagingUser";
    public static final String EXTRA_NOTIFICATION_ID = "android.intent.extra.NOTIFICATION_ID";
    public static final String EXTRA_NOTIFICATION_TAG = "android.intent.extra.NOTIFICATION_TAG";
    public static final String EXTRA_PEOPLE = "android.people";
    public static final String EXTRA_PEOPLE_LIST = "android.people.list";
    public static final String EXTRA_PICTURE = "android.picture";
    public static final String EXTRA_PICTURE_CONTENT_DESCRIPTION = "android.pictureContentDescription";
    public static final String EXTRA_PICTURE_ICON = "android.pictureIcon";
    public static final String EXTRA_PREFER_SMALL_ICON = "android.app.preferSmallIcon";
    public static final String EXTRA_PROGRESS = "android.progress";
    public static final String EXTRA_PROGRESS_INDETERMINATE = "android.progressIndeterminate";
    public static final String EXTRA_PROGRESS_MAX = "android.progressMax";
    public static final String EXTRA_REMOTE_INPUT_DRAFT = "android.remoteInputDraft";
    public static final String EXTRA_REMOTE_INPUT_HISTORY = "android.remoteInputHistory";
    public static final String EXTRA_REQUEST_PROMOTED_ONGOING = "android.requestPromotedOngoing";
    public static final String EXTRA_SELF_DISPLAY_NAME = "android.selfDisplayName";
    public static final String EXTRA_SHOW_BIG_PICTURE_WHEN_COLLAPSED = "android.showBigPictureWhenCollapsed";
    public static final String EXTRA_SHOW_CHRONOMETER = "android.showChronometer";
    public static final String EXTRA_SHOW_WHEN = "android.showWhen";
    public static final String EXTRA_SMALL_ICON = "android.icon";
    public static final String EXTRA_SUB_TEXT = "android.subText";
    public static final String EXTRA_SUMMARY_TEXT = "android.summaryText";
    public static final String EXTRA_TEMPLATE = "android.template";
    public static final String EXTRA_TEXT = "android.text";
    public static final String EXTRA_TEXT_LINES = "android.textLines";
    public static final String EXTRA_TITLE = "android.title";
    public static final String EXTRA_TITLE_BIG = "android.title.big";
    public static final String EXTRA_VERIFICATION_ICON = "android.verificationIcon";
    public static final String EXTRA_VERIFICATION_TEXT = "android.verificationText";
    public static final int FLAG_AUTO_CANCEL = 16;
    public static final int FLAG_BUBBLE = 4096;
    public static final int FLAG_FOREGROUND_SERVICE = 64;
    public static final int FLAG_GROUP_SUMMARY = 512;
    public static final int FLAG_HIGH_PRIORITY = 128;
    public static final int FLAG_INSISTENT = 4;
    public static final int FLAG_LOCAL_ONLY = 256;
    public static final int FLAG_NO_CLEAR = 32;
    public static final int FLAG_ONGOING_EVENT = 2;
    public static final int FLAG_ONLY_ALERT_ONCE = 8;
    public static final int FLAG_PROMOTED_ONGOING = 262144;
    public static final int FLAG_SHOW_LIGHTS = 1;
    public static final int FOREGROUND_SERVICE_DEFAULT = 0;
    public static final int FOREGROUND_SERVICE_DEFERRED = 2;
    public static final int FOREGROUND_SERVICE_IMMEDIATE = 1;
    public static final int GROUP_ALERT_ALL = 0;
    public static final int GROUP_ALERT_CHILDREN = 2;
    public static final int GROUP_ALERT_SUMMARY = 1;
    public static final int PRIORITY_DEFAULT = 0;
    public static final int PRIORITY_HIGH = 1;
    public static final int PRIORITY_LOW = -1;
    public static final int PRIORITY_MAX = 2;
    public static final int PRIORITY_MIN = -2;
    public static final int VISIBILITY_PRIVATE = 0;
    public static final int VISIBILITY_PUBLIC = 1;
    public static final int VISIBILITY_SECRET = -1;

    public Action[] actions;
    public String category;
    public int color;
    public PendingIntent contentIntent;
    public int defaults;
    public PendingIntent deleteIntent;
    public Bundle extras = new Bundle();
    public int flags;
    public PendingIntent fullScreenIntent;
    public int icon;
    public Bitmap largeIcon;
    public int number;
    public int priority;
    public Uri sound;
    public CharSequence tickerText;
    public long[] vibrate;
    public int visibility;
    public long when = System.currentTimeMillis();
    private String channel;
    private String group;
    private Icon small;
    private Icon large;

    public Notification() {
    }

    public Notification(int icon, CharSequence ticker, long when) {
        this.icon = icon;
        this.tickerText = ticker;
        this.when = when;
    }

    public String getChannelId() {
        return channel;
    }

    public String getGroup() {
        return group;
    }

    public Icon getSmallIcon() {
        return small;
    }

    public Icon getLargeIcon() {
        return large;
    }

    /** A button below the text. */
    public static class Action {
        public PendingIntent actionIntent;
        public int icon;
        public CharSequence title;
        private final Bundle extras = new Bundle();

        public Action(int icon, CharSequence title, PendingIntent intent) {
            this.icon = icon;
            this.title = title;
            actionIntent = intent;
        }

        public Bundle getExtras() {
            return extras;
        }

        public static final class Builder {
            private final Action action;

            public Builder(int icon, CharSequence title, PendingIntent intent) {
                action = new Action(icon, title, intent);
            }

            public Builder(Icon icon, CharSequence title, PendingIntent intent) {
                action = new Action(0, title, intent);
            }

            public Builder addExtras(Bundle extras) {
                action.extras.putAll(extras);
                return this;
            }

            public Action build() {
                return action;
            }
        }
    }

    public interface Extender {
        Builder extend(Builder builder);
    }

    /** How the message looks when it is large. */
    public abstract static class Style {
        protected Builder mBuilder;
        CharSequence bigTitle;
        CharSequence summary;

        public Style() {
        }

        public void setBuilder(Builder builder) {
            mBuilder = builder;
            if (builder != null) {
                builder.setStyle(this);
            }
        }

        public Notification build() {
            return mBuilder.build();
        }

        void fill(Bundle extras) {
            if (bigTitle != null) {
                extras.putCharSequence(EXTRA_TITLE_BIG, bigTitle);
            }
            if (summary != null) {
                extras.putCharSequence(EXTRA_SUMMARY_TEXT, summary);
            }
        }
    }

    public static class BigTextStyle extends Style {
        private CharSequence text;

        public BigTextStyle() {
        }

        public BigTextStyle bigText(CharSequence text) {
            this.text = text;
            return this;
        }

        public BigTextStyle setBigContentTitle(CharSequence title) {
            bigTitle = title;
            return this;
        }

        public BigTextStyle setSummaryText(CharSequence text) {
            summary = text;
            return this;
        }

        @Override
        void fill(Bundle extras) {
            super.fill(extras);
            extras.putCharSequence(EXTRA_BIG_TEXT, text);
        }
    }

    public static class InboxStyle extends Style {
        private final ArrayList<CharSequence> lines = new ArrayList<>();

        public InboxStyle() {
        }

        public InboxStyle addLine(CharSequence line) {
            lines.add(line);
            return this;
        }

        public InboxStyle setBigContentTitle(CharSequence title) {
            bigTitle = title;
            return this;
        }

        public InboxStyle setSummaryText(CharSequence text) {
            summary = text;
            return this;
        }

        @Override
        void fill(Bundle extras) {
            super.fill(extras);
            extras.putCharSequenceArray(EXTRA_TEXT_LINES, lines.toArray(new CharSequence[0]));
        }
    }

    public static class BigPictureStyle extends Style {
        private Bitmap picture;

        public BigPictureStyle() {
        }

        public BigPictureStyle bigPicture(Bitmap picture) {
            this.picture = picture;
            return this;
        }

        public BigPictureStyle bigLargeIcon(Bitmap icon) {
            return this;
        }

        public BigPictureStyle setBigContentTitle(CharSequence title) {
            bigTitle = title;
            return this;
        }

        public BigPictureStyle setSummaryText(CharSequence text) {
            summary = text;
            return this;
        }

        @Override
        void fill(Bundle extras) {
            super.fill(extras);
            extras.putParcelable(EXTRA_PICTURE, picture);
        }
    }

    public static class Builder {
        private final Notification made = new Notification();
        private final List<Action> actions = new ArrayList<>();
        private Style style;

        public Builder(Context context, String channel) {
            made.channel = channel;
        }

        @Deprecated
        public Builder(Context context) {
        }

        public Notification build() {
            made.actions = actions.isEmpty() ? null : actions.toArray(new Action[0]);
            if (style != null) {
                style.fill(made.extras);
            }
            return made;
        }

        @Deprecated
        public Notification getNotification() {
            return build();
        }

        private Builder text(String name, CharSequence text) {
            made.extras.putCharSequence(name, text);
            return this;
        }

        public Builder setContentTitle(CharSequence title) {
            return text(EXTRA_TITLE, title);
        }

        public Builder setContentText(CharSequence text) {
            return text(EXTRA_TEXT, text);
        }

        public Builder setSubText(CharSequence text) {
            return text(EXTRA_SUB_TEXT, text);
        }

        public Builder setContentInfo(CharSequence text) {
            return text(EXTRA_INFO_TEXT, text);
        }

        public Builder setSettingsText(CharSequence text) {
            return this;
        }

        public Builder setTicker(CharSequence text) {
            made.tickerText = text;
            return this;
        }

        public Builder setSmallIcon(int id) {
            made.icon = id;
            return this;
        }

        public Builder setSmallIcon(int id, int level) {
            return setSmallIcon(id);
        }

        public Builder setSmallIcon(Icon icon) {
            made.small = icon;
            return this;
        }

        public Builder setLargeIcon(Bitmap icon) {
            made.largeIcon = icon;
            return this;
        }

        public Builder setLargeIcon(Icon icon) {
            made.large = icon;
            return this;
        }

        public Builder setContentIntent(PendingIntent intent) {
            made.contentIntent = intent;
            return this;
        }

        public Builder setDeleteIntent(PendingIntent intent) {
            made.deleteIntent = intent;
            return this;
        }

        public Builder setFullScreenIntent(PendingIntent intent, boolean isImportant) {
            made.fullScreenIntent = intent;
            return this;
        }

        public Builder addAction(int icon, CharSequence title, PendingIntent intent) {
            return addAction(new Action(icon, title, intent));
        }

        public Builder addAction(Action action) {
            actions.add(action);
            return this;
        }

        public Builder setActions(Action... actions) {
            this.actions.clear();
            java.util.Collections.addAll(this.actions, actions);
            return this;
        }

        public Builder setStyle(Style style) {
            if (this.style != style) {
                this.style = style;
                if (style != null) {
                    style.setBuilder(this);
                }
            }
            return this;
        }

        public Style getStyle() {
            return style;
        }

        public Builder extend(Extender extender) {
            return extender.extend(this);
        }

        public Builder setFlag(int flag, boolean isOn) {
            made.flags = isOn ? made.flags | flag : made.flags & ~flag;
            return this;
        }

        public Builder setOngoing(boolean isOn) {
            return setFlag(FLAG_ONGOING_EVENT, isOn);
        }

        public Builder setAutoCancel(boolean isOn) {
            return setFlag(FLAG_AUTO_CANCEL, isOn);
        }

        public Builder setOnlyAlertOnce(boolean isOn) {
            return setFlag(FLAG_ONLY_ALERT_ONCE, isOn);
        }

        public Builder setLocalOnly(boolean isOn) {
            return setFlag(FLAG_LOCAL_ONLY, isOn);
        }

        public Builder setGroupSummary(boolean isOn) {
            return setFlag(FLAG_GROUP_SUMMARY, isOn);
        }

        public Builder setGroup(String group) {
            made.group = group;
            return this;
        }

        public Builder setChannelId(String channel) {
            made.channel = channel;
            return this;
        }

        public Builder setCategory(String category) {
            made.category = category;
            return this;
        }

        public Builder setColor(int color) {
            made.color = color;
            return this;
        }

        public Builder setColorized(boolean isOn) {
            made.extras.putBoolean(EXTRA_COLORIZED, isOn);
            return this;
        }

        public Builder setNumber(int number) {
            made.number = number;
            return this;
        }

        public Builder setPriority(int priority) {
            made.priority = priority;
            return this;
        }

        public Builder setDefaults(int defaults) {
            made.defaults = defaults;
            return this;
        }

        public Builder setSound(Uri sound) {
            made.sound = sound;
            return this;
        }

        public Builder setVibrate(long[] pattern) {
            made.vibrate = pattern;
            return this;
        }

        public Builder setLights(int color, int on, int off) {
            return this;
        }

        public Builder setVisibility(int visibility) {
            made.visibility = visibility;
            return this;
        }

        public Builder setPublicVersion(Notification notification) {
            return this;
        }

        public Builder setWhen(long when) {
            made.when = when;
            return this;
        }

        public Builder setShowWhen(boolean isOn) {
            made.extras.putBoolean(EXTRA_SHOW_WHEN, isOn);
            return this;
        }

        public Builder setUsesChronometer(boolean isOn) {
            made.extras.putBoolean(EXTRA_SHOW_CHRONOMETER, isOn);
            return this;
        }

        public Builder setProgress(int most, int now, boolean isUnknown) {
            made.extras.putInt(EXTRA_PROGRESS_MAX, most);
            made.extras.putInt(EXTRA_PROGRESS, now);
            made.extras.putBoolean(EXTRA_PROGRESS_INDETERMINATE, isUnknown);
            return this;
        }

        public Builder setSortKey(String key) {
            return this;
        }

        public Builder setShortcutId(String id) {
            return this;
        }

        public Builder setTimeoutAfter(long milliseconds) {
            return this;
        }

        public Builder setBadgeIconType(int type) {
            return this;
        }

        public Builder setGroupAlertBehavior(int behavior) {
            return this;
        }

        public Builder setForegroundServiceBehavior(int behavior) {
            return this;
        }

        public Builder addExtras(Bundle extras) {
            if (extras != null) {
                made.extras.putAll(extras);
            }
            return this;
        }

        public Builder setExtras(Bundle extras) {
            made.extras = extras == null ? new Bundle() : extras;
            return this;
        }

        public Bundle getExtras() {
            return made.extras;
        }
    }
}


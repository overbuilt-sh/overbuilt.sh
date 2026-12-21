import { Link, defineFeature, formatDateTime, formatRelative, navigate, useQueryClient } from "@overbuilt/runtime";
import { PageHeader } from "@overbuilt/shell";
import { AlarmClockIcon, BellIcon, Button, CheckIcon, EmptyState, MessageIcon, Skeleton, UserPlusIcon, cx } from "@overbuilt/ui";
import { useEffect, useMemo, useState } from "react";
import { homeApi } from "../../api";
import { LoadError } from "../../components/atoms";
import { Markdown } from "../../components/Markdown";
import { TaskListBody } from "../../components/TaskSheet";
import { ListToolbar, ViewTabs } from "../../components/views";
import type { Notification } from "../../lib/model";
import { TASKS_KEY, useNotifications, useTasksMutation } from "../../lib/queries";
import "./notifications.css";

/*
 * Reminders, assignments and comments for you. The bell in the chrome is the
 * way in from anywhere, with the unread count, so there's no nav entry too;
 * the page lists them and marks them read.
 */

const POLL_MS = 60_000;

function NotificationBell() {
  const notifications = useNotifications();
  const unread = notifications.data?.unread ?? 0;
  const { refetch } = notifications;
  // New notifications arrive without anyone here doing anything, so check now and then.
  useEffect(() => {
    const timer = window.setInterval(() => {
      if (document.visibilityState === "visible") void refetch();
    }, POLL_MS);
    return () => window.clearInterval(timer);
  }, [refetch]);
  const label = unread > 0 ? `Notifications, ${unread} unread` : "Notifications";
  return (
    <Link to="/notifications" className="ob-button notif-bell" data-variant="ghost" data-size="icon" aria-label={label} title={label}>
      <BellIcon />
      {unread > 0 ? (
        <span className="notif-bell-badge" aria-hidden="true">
          {unread > 99 ? "99+" : unread}
        </span>
      ) : null}
    </Link>
  );
}

const KIND_ICONS: Record<string, typeof BellIcon> = {
  reminder: AlarmClockIcon,
  assigned: UserPlusIcon,
  comment: MessageIcon,
};

type Filter = "all" | "unread";

function NotificationsPage() {
  const notifications = useNotifications();
  const [filter, setFilter] = useState<Filter>("all");
  const markRead = useTasksMutation((ids: string[]) => homeApi.markRead({ ids }), { errorTitle: "Couldn't mark as read" });
  const list = notifications.data?.notifications ?? [];
  const shown = useMemo(() => (filter === "unread" ? list.filter((n) => !n.read) : list), [list, filter]);
  const unread = notifications.data?.unread ?? 0;

  return (
    <>
      <PageHeader
        title="Notifications"
        description="Reminders, tasks assigned to you, and comments on tasks you're part of."
        actions={
          <Button variant="outline" size="sm" onClick={() => markRead.mutate([])} disabled={unread === 0} loading={markRead.isPending}>
            <CheckIcon />
            Mark all as read
          </Button>
        }
      />
      <ListToolbar
        tabs={
          <ViewTabs
            label="Show"
            value={filter}
            onChange={setFilter}
            tabs={[
              { value: "all", label: "All" },
              { value: "unread", label: `Unread${unread ? ` (${unread})` : ""}` },
            ]}
          />
        }
      />
      <TaskListBody>
      {notifications.isLoading ? (
        <div className="notif-list">
          {Array.from({ length: 4 }, (_, i) => (
            <Skeleton key={i} height="4rem" />
          ))}
        </div>
      ) : notifications.isError ? (
        <LoadError error={notifications.error} retry={() => void notifications.refetch()} what="notifications" />
      ) : shown.length === 0 ? (
        <EmptyState
          icon={<BellIcon />}
          title={filter === "unread" ? "No unread notifications" : "No notifications yet"}
          description="When someone assigns you a task or comments on one you're part of, or a reminder comes due, it shows up here."
        />
      ) : (
        <ul className="notif-list">
          {shown.map((n) => (
            <NotificationItem key={n.id} notification={n} onRead={() => markRead.mutate([n.id])} />
          ))}
        </ul>
      )}
      </TaskListBody>
    </>
  );
}

function NotificationItem({ notification: n, onRead }: { notification: Notification; onRead: () => void }) {
  const Icon = KIND_ICONS[n.kind] ?? BellIcon;
  const queryClient = useQueryClient();
  const open = () => {
    if (!n.read) {
      // Mark it read in the background; the task opens at once.
      void homeApi
        .markRead({ ids: [n.id] })
        .then(() => queryClient.invalidate(TASKS_KEY))
        .catch(() => undefined);
    }
    if (n.taskId) navigate(`/notifications?task=${encodeURIComponent(n.taskId)}`);
  };
  return (
    <li className={cx("notif-item")} data-unread={!n.read || undefined}>
      <span className="notif-icon" data-kind={n.kind}>
        <Icon />
      </span>
      <button type="button" className="notif-main" onClick={open} disabled={!n.taskId && n.read}>
        <span className="notif-title">
          {!n.read ? <span className="ob-sr-only">Unread: </span> : null}
          {n.title}
        </span>
        {n.body ? <Markdown source={n.body} className="notif-body" /> : null}
        <span className="notif-meta">
          {n.actor ? `${n.actor.name} · ` : ""}
          <time dateTime={n.createdAt} title={formatDateTime(n.createdAt)}>
            {formatRelative(n.createdAt)}
          </time>
        </span>
      </button>
      {!n.read ? (
        <Button variant="ghost" size="icon-sm" aria-label={`Mark “${n.title}” as read`} title="Mark as read" onClick={onRead} className="notif-read">
          <span className="notif-dot" aria-hidden="true" />
        </Button>
      ) : null}
    </li>
  );
}

export const notifications = defineFeature({
  id: "notifications",
  routes: [{ path: "/notifications", component: NotificationsPage }],
  slots: { header: NotificationBell },
});

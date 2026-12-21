import type { Connection } from "@contracts/identity/v1/types";
import { defineFeature, errorMessage, formatDateTime, formatRelative, useQuery, useQueryClient } from "@overbuilt/runtime";
import { Alert, Button, Card, ConfirmDialog, EmptyState, ExternalLinkIcon, GridIcon, Skeleton, toast } from "@overbuilt/ui";
import { useState } from "react";
import { oauth, tokens } from "../../api";
import { PageBody, PageHeader } from "../../components/page";
import { permissionLabels, resourceSummary } from "../api-tokens/policy";
import "./connected-apps.css";

/* Apps the user let act for them through OAuth, such as MCP clients, and disconnecting them. */

const CONNECTIONS_KEY = ["identity", "connections"];

function ConnectedAppsPage() {
  const queryClient = useQueryClient();
  const list = useQuery(CONNECTIONS_KEY, () => oauth.listConnections({}));
  const catalog = useQuery(["identity", "permissions"], () => tokens.listPermissions({}), { staleTime: 5 * 60_000 });
  const [disconnecting, setDisconnecting] = useState<Connection | null>(null);
  const items = list.data?.connections ?? [];

  const disconnect = async (connection: Connection) => {
    try {
      await oauth.revokeConnection({ id: connection.id ?? "" });
      await queryClient.invalidate(CONNECTIONS_KEY);
      toast.success(`${connection.client?.name ?? "The app"} disconnected`, "Its access ended right away.");
    } catch (err) {
      toast.error("Couldn't disconnect the app", errorMessage(err));
      throw err;
    }
  };

  return (
    <>
      <PageHeader
        title="Connected apps"
        description="Apps you've allowed to use your account, such as AI assistants connected over MCP. Disconnect any you no longer use."
      />
      <PageBody width="narrow">
      {list.isLoading ? (
        <Card>
          <ul className="connections-list" aria-busy="true" aria-label="Loading connected apps">
            {[0, 1].map((i) => (
              <li key={i} className="connections-item">
                <Skeleton width="2.5rem" height="2.5rem" radius="var(--radius)" />
                <div style={{ display: "grid", gap: "0.5rem", flex: 1 }}>
                  <Skeleton width="9rem" />
                  <Skeleton width="16rem" height="0.75rem" />
                </div>
              </li>
            ))}
          </ul>
        </Card>
      ) : list.isError ? (
        <Alert
          variant="destructive"
          title="Couldn't load your connected apps"
          action={
            <Button size="sm" variant="outline" onClick={() => void list.refetch()}>
              Retry
            </Button>
          }
        >
          {errorMessage(list.error)}
        </Alert>
      ) : items.length === 0 ? (
        <EmptyState
          icon={<GridIcon />}
          title="No connected apps"
          description="When you connect an app, such as Claude or Cursor through the Tasks MCP server, it shows up here."
        />
      ) : (
        <Card>
          <ul className="connections-list">
            {items.map((c) => {
              const name = c.client?.name ?? "Unnamed app";
              const permissions = permissionLabels(
                (c.policies ?? []).flatMap((p) => p.permissions ?? []),
                catalog.data?.permissions,
              );
              return (
                <li key={c.id} className="connections-item">
                  <span className="connections-mark" aria-hidden="true">
                    {name.trim().charAt(0).toUpperCase()}
                  </span>
                  <div className="connections-body">
                    <p className="connections-title">
                      {name}
                      {c.client?.clientUri ? (
                        <a href={c.client.clientUri} target="_blank" rel="noreferrer noopener" className="connections-link" aria-label={`${name} website`}>
                          <ExternalLinkIcon />
                        </a>
                      ) : null}
                    </p>
                    <p className="connections-permissions">{[...new Set(permissions)].join(", ")}</p>
                    <p className="connections-meta">
                      <span>{resourceSummary(c.policies)}</span>
                      {c.createdAt ? <span>Connected {formatDateTime(c.createdAt)}</span> : null}
                      <span title={c.lastUsedAt ? formatDateTime(c.lastUsedAt) : undefined}>
                        {c.lastUsedAt ? `Last used ${formatRelative(c.lastUsedAt)}` : "Not used yet"}
                      </span>
                    </p>
                  </div>
                  <Button variant="outline" size="sm" onClick={() => setDisconnecting(c)}>
                    Disconnect
                  </Button>
                </li>
              );
            })}
          </ul>
        </Card>
      )}
      <ConfirmDialog
        open={disconnecting !== null}
        onOpenChange={(open) => !open && setDisconnecting(null)}
        title={`Disconnect ${disconnecting?.client?.name ?? "this app"}?`}
        description="It loses access right away. To use it again, you'll connect it again and approve what it may do."
        confirmLabel="Disconnect"
        onConfirm={() => (disconnecting ? disconnect(disconnecting) : undefined)}
      />
      </PageBody>
    </>
  );
}

export const connectedApps = defineFeature({
  id: "connected-apps",
  routes: [{ path: "/connections", component: ConnectedAppsPage, title: "Connected apps" }],
  nav: { label: "Connected apps", icon: GridIcon, section: "Developer", order: 35 },
});

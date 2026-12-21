import type { ApiToken } from "@contracts/identity/v1/types";
import { Link, errorMessage, formatDate, formatDateTime, formatRelative, useQuery, useQueryClient } from "@overbuilt/runtime";
import {
  Alert,
  Badge,
  Button,
  Card,
  ConfirmDialog,
  EmptyState,
  KeyIcon,
  PlusIcon,
  Skeleton,
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
  TrashIcon,
  buttonProps,
  toast,
} from "@overbuilt/ui";
import { useState } from "react";
import { tokens } from "../../api";
import { PageBody, PageHeader } from "../../components/page";
import { permissionLabels, resourceSummary } from "./policy";

export const TOKENS_KEY = ["identity", "tokens"];
export const PERMISSIONS_KEY = ["identity", "permissions"];

export function TokensPage() {
  const queryClient = useQueryClient();
  const list = useQuery(TOKENS_KEY, () => tokens.listTokens({}));
  const catalog = useQuery(PERMISSIONS_KEY, () => tokens.listPermissions({}), { staleTime: 5 * 60_000 });
  const [revoking, setRevoking] = useState<ApiToken | null>(null);
  const items = list.data?.tokens ?? [];

  const createButton = (
    <Link to="/tokens/new" {...buttonProps({ size: "sm" })}>
      <PlusIcon />
      Create token
    </Link>
  );

  return (
    <>
      <PageHeader
        title="API tokens"
        description="Tokens let scripts and AI agents use Overbuilt as you, limited to the permissions you choose."
        actions={items.length > 0 ? createButton : undefined}
      />
      <PageBody width="narrow">

      {list.isLoading ? (
        <Card>
          <div style={{ display: "grid", gap: "1.25rem", padding: "1.5rem" }} aria-busy="true" aria-label="Loading tokens">
            {[0, 1, 2].map((i) => (
              <div key={i} style={{ display: "flex", gap: "2rem", alignItems: "center" }}>
                <Skeleton width="10rem" />
                <Skeleton width="8rem" />
                <Skeleton width="5rem" className="hide-sm" />
              </div>
            ))}
          </div>
        </Card>
      ) : list.isError ? (
        <Alert
          variant="destructive"
          title="Couldn't load your tokens"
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
          icon={<KeyIcon />}
          title="No API tokens yet"
          description="Create a token to let a script or an AI agent act on your behalf. You choose exactly what it can do, and can revoke it any time."
          action={createButton}
        />
      ) : (
        <Card>
          <Table label="API tokens" className="tokens-table">
            <TableHead>
              <TableRow>
                <TableHeader>Name</TableHeader>
                <TableHeader>Permissions</TableHeader>
                <TableHeader className="hide-sm">Last used</TableHeader>
                <TableHeader className="hide-sm">Expires</TableHeader>
                <TableHeader align="right">
                  <span className="ob-sr-only">Actions</span>
                </TableHeader>
              </TableRow>
            </TableHead>
            <TableBody>
              {items.map((t) => {
                const permissions = permissionLabels([...new Set((t.policies ?? []).flatMap((p) => p.permissions ?? []))], catalog.data?.permissions);
                const expired = t.expiresAt ? new Date(t.expiresAt).getTime() < Date.now() : false;
                return (
                  <TableRow key={t.id}>
                    <TableCell>
                      <div className="tokens-name">
                        <span>{t.name}</span>
                        <code>{t.prefix}…</code>
                      </div>
                    </TableCell>
                    <TableCell>
                      <div className="tokens-perms">
                        {permissions.slice(0, 2).map((p) => (
                          <Badge key={p} variant="secondary">
                            {p}
                          </Badge>
                        ))}
                        {permissions.length > 2 ? (
                          <Badge variant="outline" title={permissions.slice(2).join(", ")}>
                            +{permissions.length - 2}
                          </Badge>
                        ) : null}
                      </div>
                      <div className="tokens-sub">{resourceSummary(t.policies)}</div>
                    </TableCell>
                    <TableCell className="hide-sm">
                      {t.lastUsedAt ? (
                        <time dateTime={t.lastUsedAt} title={formatDateTime(t.lastUsedAt)}>
                          {formatRelative(t.lastUsedAt)}
                        </time>
                      ) : (
                        <span className="muted">Never</span>
                      )}
                    </TableCell>
                    <TableCell className="hide-sm">
                      {expired ? (
                        <Badge variant="destructive">Expired</Badge>
                      ) : t.expiresAt ? (
                        <time dateTime={t.expiresAt} title={formatDateTime(t.expiresAt)}>
                          {formatDate(t.expiresAt)}
                        </time>
                      ) : (
                        <span className="muted">Never</span>
                      )}
                    </TableCell>
                    <TableCell align="right">
                      <Button variant="ghost" size="icon-sm" aria-label={`Revoke ${t.name}`} title="Revoke" onClick={() => setRevoking(t)} className="tokens-revoke">
                        <TrashIcon />
                      </Button>
                    </TableCell>
                  </TableRow>
                );
              })}
            </TableBody>
          </Table>
        </Card>
      )}

      <ConfirmDialog
        open={revoking !== null}
        onOpenChange={(open) => !open && setRevoking(null)}
        title={`Revoke “${revoking?.name ?? ""}”?`}
        description="Anything using this token stops working immediately. This can't be undone."
        confirmLabel="Revoke token"
        onConfirm={async () => {
          if (!revoking) return;
          try {
            await tokens.revokeToken({ id: revoking.id ?? "" });
            await queryClient.invalidate(TOKENS_KEY);
            await queryClient.invalidate(["api", "identity"]);
            toast.success("Token revoked", `${revoking.name} no longer works.`);
          } catch (err) {
            toast.error("Couldn't revoke the token", errorMessage(err));
            throw err;
          }
        }}
      />
      </PageBody>
    </>
  );
}

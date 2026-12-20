// Features and apps
export { defineFeature } from "./feature";
export type { ActiveRoute, AuthRequirement, Feature, FeatureNav, FeatureRoute, IconComponent, NavItem, NavSection, RouteProps, ShellProps } from "./feature";
export { buildNav, createApp, guard } from "./app";
export type { App, CreateAppOptions } from "./app";

// Routing
export { Link, Redirect, buildPath, findRoute, matchPath, navigate, setSearchParams, useIsActive, useLocation, useNavigate, useSearchParams } from "./router";
export type { LinkProps, NavigateOptions, Params, RouterLocation } from "./router";

// Data
export { QueryClient, QueryClientProvider, hashKey, keyStartsWith, useMutation, useQuery, useQueryClient } from "./query";
export type { QueryKey, QueryState, UseMutationOptions, UseMutationResult, UseQueryOptions, UseQueryResult } from "./query";

// APIs, session and sign-in
export { configureRuntime, envUrl, runtimeConfig } from "./config";
export type { RuntimeConfig } from "./config";
export { HttpError, apiFetch, apiRequest, createClient, errorMessage, errorStatus, onUnauthorized } from "./api";
export type { ApiClientConstructor, ApiClientOptions, ApiRequest } from "./api";
export { SESSION_KEY, SessionProvider, useSession, useUser } from "./session";
export type { Session, SessionStatus, SessionUser } from "./session";
export { isAllowedReturnTo, safeReturnTo, signInUrl } from "./return-to";
export { formatDate, formatDateTime, formatRelative } from "./format";

// Schema-driven features
export { derivedFeatureId, featuresFromOpenApi } from "./schema/features";
export type { OpenApiInput, SchemaFeatureOptions } from "./schema/features";
export { fillPath, groupOperations, isListOperation, listItems, modelFromDocs, operationFields, queryKeyFor } from "./schema/derive";
export type { GroupModel, ResourceModel, StandaloneKind, StandaloneModel } from "./schema/derive";
export {
  columnsFromSchema,
  fieldFromSchema,
  fieldsFromSchema,
  humanize,
  initialValues,
  singular,
  toPayload,
  validateValues,
} from "./schema/fields";
export type { Column, FieldSpec, FieldValue, FormValues } from "./schema/fields";
export { collectOperations, normalizeDocs, resolveSchema } from "./schema/openapi";
export type { JsonSchema, OpenApiDocument, Operation } from "./schema/openapi";
export { SchemaField, SchemaFields } from "./schema/form";
export { CellValue, GroupPage, MethodBadge, OperationDialog, ResourceView, ResultView, StandaloneView } from "./schema/views";
export type { OperationOverrides, OperationViewProps } from "./schema/views";

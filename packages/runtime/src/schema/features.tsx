import { CodeIcon } from "@overbuilt/ui";
import { defineFeature, type AuthRequirement, type Feature, type IconComponent } from "../feature";
import { modelFromDocs, slugify, type GroupModel } from "./derive";
import { normalizeDocs, type OpenApiDocument, type Operation } from "./openapi";
import { GroupPage, type OperationOverrides } from "./views";

export interface SchemaFeatureOptions {
  /** Where derived pages mount: `${basePath}/<service>/<interface>`. Default "/api". */
  basePath?: string;
  /** Nav section for every derived feature. Default "API explorer". */
  section?: string;
  /** Auth for derived routes. Default "required". */
  auth?: AuthRequirement;
  /** Nav order of the first derived entry; later ones follow. Default 1000. */
  order?: number;
  icon?: IconComponent;
  /** Feature ids are `${idPrefix}.<service>.<interface>`. Default "api". */
  idPrefix?: string;
  /**
   * Per operation id: `false` drops the derived view (a hand-written feature
   * covers it), a component replaces it in place.
   */
  overrides?: OperationOverrides;
  /** Keep only matching operations. */
  include?: (op: Operation) => boolean;
}

export type OpenApiInput = OpenApiDocument | OpenApiDocument[] | Record<string, unknown>;

/** The id a derived feature gets, so a hand-written feature can replace it by reusing the id. */
export function derivedFeatureId(group: Pick<GroupModel, "service" | "tag">, idPrefix = "api"): string {
  return `${idPrefix}.${slugify(group.service)}.${slugify(group.tag)}`;
}

/**
 * Derives features from OpenAPI documents, one per interface (tag): lists
 * become tables, POST/PATCH become generated forms, DELETE `/{id}` a row
 * action, and other operations forms or read-only views.
 *
 * `docs` can be an `import.meta.glob(..., { eager: true })` result, a list, or
 * one document.
 */
export function featuresFromOpenApi(docs: OpenApiInput, options: SchemaFeatureOptions = {}): Feature[] {
  const { basePath = "/api", section = "API explorer", auth = "required", order = 1000, icon = CodeIcon, idPrefix = "api", overrides = {} } = options;
  const include = (op: Operation) => overrides[op.id] !== false && (options.include?.(op) ?? true);
  const groups = modelFromDocs(normalizeDocs(docs), include).filter((g) => g.resources.length > 0 || g.operations.length > 0);

  return groups.map((group, index) =>
    defineFeature({
      id: derivedFeatureId(group, idPrefix),
      auth,
      routes: [
        {
          path: `${basePath.replace(/\/$/, "")}/${slugify(group.service)}/${slugify(group.tag)}`,
          component: () => <GroupPage group={group} overrides={overrides} />,
          title: `${group.label} API`,
        },
      ],
      nav: { label: group.label, icon, section, order: order + index },
    }),
  );
}

import { Link } from "@overbuilt/runtime";
import { ArrowLeftIcon, EmptyState, SearchIcon, buttonProps } from "@overbuilt/ui";

export function NotFound() {
  return (
    <div style={{ padding: "3rem 0" }}>
      <EmptyState
        icon={<SearchIcon />}
        title="Page not found"
        description="The page you're looking for doesn't exist or has moved."
        action={
          <Link to="/" {...buttonProps({ variant: "outline" })}>
            <ArrowLeftIcon />
            Back home
          </Link>
        }
      />
    </div>
  );
}

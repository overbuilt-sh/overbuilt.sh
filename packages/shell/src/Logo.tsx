import { OverbuiltMark } from "@overbuilt/ui";

/** The Overbuilt mark, in the text color, beside an app's name. */
export function Logo({ size = 22 }: { size?: number }) {
  return <OverbuiltMark width={size} height={size} className="shell-logo" />;
}

import type { SVGProps } from "react";
import { cx } from "./cx";

/*
 * The Overbuilt brand, drawn in currentColor so it follows the theme. The
 * source files (and PNGs for elsewhere) are in docs/brand/.
 */

const MARK = "M290 104H166L104 166V194H172L194 172H290Z";

function MarkPaths() {
  return (
    <>
      {[0, 90, 180, 270].map((angle) => (
        <path key={angle} transform={`rotate(${angle} 256 256)`} d={MARK} />
      ))}
    </>
  );
}

type BrandProps = Omit<SVGProps<SVGSVGElement>, "viewBox"> & { title?: string };

/** The mark alone: four interlocking brackets. Decorative unless given a title. */
export function OverbuiltMark({ title, className, ...props }: BrandProps) {
  return (
    <svg
      viewBox="104 104 304 304"
      fill="currentColor"
      role={title ? "img" : undefined}
      aria-hidden={title ? undefined : true}
      className={cx("ob-brand-mark", className)}
      {...props}
    >
      {title ? <title>{title}</title> : null}
      <MarkPaths />
    </svg>
  );
}

/**
 * The mark being put together: each bracket comes loose and locks back in, one
 * after the other. For something at work, such as an AI app on a task. Holds
 * still, as the plain mark, when motion is reduced.
 */
export function WorkingMark({ title, className, ...props }: BrandProps) {
  return (
    <svg
      viewBox="84 84 344 344"
      fill="currentColor"
      role={title ? "img" : undefined}
      aria-hidden={title ? undefined : true}
      className={cx("ob-working-mark", className)}
      {...props}
    >
      {title ? <title>{title}</title> : null}
      {[0, 90, 180, 270].map((angle) => (
        <g key={angle} transform={`rotate(${angle} 256 256)`}>
          <path d={MARK} />
        </g>
      ))}
    </svg>
  );
}

/** The mark and "overbuilt". Reads as "Overbuilt" to screen readers. */
export function OverbuiltWordmark({ title = "Overbuilt", className, ...props }: BrandProps) {
  return (
    <svg viewBox="12 12 661 114" fill="currentColor" role="img" className={cx("ob-brand-wordmark", className)} {...props}>
      <title>{title}</title>
      <g transform="translate(12 12) scale(.375) translate(-104 -104)">
        <MarkPaths />
      </g>
      <g transform="translate(154 13)" fillRule="evenodd">
        <path transform="translate(0 0)" d="M35 29C57 29 70 42 70 65S57 101 35 101 0 88 0 65 13 29 35 29ZM35 46C25 46 21 53 21 65S25 84 35 84 49 77 49 65 45 46 35 46Z" />
        <path transform="translate(69 0)" d="M0 31H22L36 78 50 31H71L47 99H24Z" />
        <path transform="translate(139 0)" d="M68 70H20Q21 85 36 85Q46 85 49 78H68Q62 101 35 101C13 101 0 87 0 65S14 29 35 29Q68 29 68 65ZM20 57H48Q47 45 35 45Q23 45 20 57Z" />
        <path transform="translate(214 0)" d="M0 31H20V43Q26 28 44 30V50H38Q21 50 21 68V99H0Z" />
        <path transform="translate(264 0)" d="M0 5H21V39Q28 29 41 29C59 29 70 43 70 65S59 101 41 101Q27 101 20 90V99H0ZM35 46C26 46 20 53 20 65S26 84 35 84 49 77 49 65 44 46 35 46Z" />
        <path transform="translate(339 0)" d="M0 31H21V70Q21 83 32 83Q44 83 44 69V31H65V99H45V90Q38 101 23 101Q0 101 0 74Z" />
        <path transform="translate(414 0)" d="M0 5H21V22H0ZM0 31H21V99H0Z" />
        <path transform="translate(445 0)" d="M0 5H21V99H0Z" />
        <path transform="translate(471 0)" d="M0 31H11V12H32V31H48V47H32V76Q32 83 39 83H48V99H34Q11 99 11 78V47H0Z" />
      </g>
    </svg>
  );
}

import type { ReactNode, SVGProps } from "react";

/*
 * A small set of stroke icons on a 24px grid, drawn for this design system.
 * Icons are decorative by default (aria-hidden); pass `title` to give one an
 * accessible name.
 */

export interface IconProps extends Omit<SVGProps<SVGSVGElement>, "children"> {
  size?: number | string;
  title?: string;
}

function makeIcon(name: string, body: ReactNode) {
  function Icon({ size, title, className, ...rest }: IconProps) {
    return (
      <svg
        xmlns="http://www.w3.org/2000/svg"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth={1.75}
        strokeLinecap="round"
        strokeLinejoin="round"
        width={size}
        height={size}
        className={className ? `ob-icon ${className}` : "ob-icon"}
        aria-hidden={title ? undefined : true}
        role={title ? "img" : undefined}
        focusable="false"
        {...rest}
      >
        {title ? <title>{title}</title> : null}
        {body}
      </svg>
    );
  }
  Icon.displayName = `${name}Icon`;
  return Icon;
}

export const CheckIcon = makeIcon("Check", <path d="M5 12.5l4.5 4.5L19 7.5" />);
export const XIcon = makeIcon("X", <path d="M6 6l12 12M18 6L6 18" />);
export const PlusIcon = makeIcon("Plus", <path d="M12 5v14M5 12h14" />);
export const MinusIcon = makeIcon("Minus", <path d="M5 12h14" />);
export const ChevronDownIcon = makeIcon("ChevronDown", <path d="M6 9l6 6 6-6" />);
export const ChevronUpIcon = makeIcon("ChevronUp", <path d="M6 15l6-6 6 6" />);
export const ChevronRightIcon = makeIcon("ChevronRight", <path d="M9 6l6 6-6 6" />);
export const ChevronLeftIcon = makeIcon("ChevronLeft", <path d="M15 6l-6 6 6 6" />);
export const ChevronsUpDownIcon = makeIcon("ChevronsUpDown", <path d="M8 9l4-4 4 4M8 15l4 4 4-4" />);
export const ArrowRightIcon = makeIcon("ArrowRight", <path d="M5 12h14M13 6l6 6-6 6" />);
export const ArrowLeftIcon = makeIcon("ArrowLeft", <path d="M19 12H5M11 6l-6 6 6 6" />);
export const SlidersIcon = makeIcon(
  "Sliders",
  <>
    <path d="M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M20 18h0" />
    <circle cx="16" cy="6" r="2" />
    <circle cx="10" cy="12" r="2" />
    <circle cx="18" cy="18" r="2" />
  </>,
);
export const ArrowUpIcon = makeIcon("ArrowUp", <path d="M12 19V5M5 12l7-7 7 7" />);
export const ArrowUpRightIcon = makeIcon("ArrowUpRight", <path d="M7 17L17 7M8 7h9v9" />);
export const ExternalLinkIcon = makeIcon(
  "ExternalLink",
  <>
    <path d="M14 4h6v6M20 4l-9 9" />
    <path d="M18 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4" />
  </>,
);
export const MenuIcon = makeIcon("Menu", <path d="M4 7h16M4 12h16M4 17h16" />);
export const MoreHorizontalIcon = makeIcon(
  "MoreHorizontal",
  <>
    <circle cx="5.5" cy="12" r="1" fill="currentColor" />
    <circle cx="12" cy="12" r="1" fill="currentColor" />
    <circle cx="18.5" cy="12" r="1" fill="currentColor" />
  </>,
);
export const TrashIcon = makeIcon(
  "Trash",
  <>
    <path d="M4 7h16M9.5 7V4.5h5V7" />
    <path d="M6 7l1 12.5a1.5 1.5 0 0 0 1.5 1.5h7a1.5 1.5 0 0 0 1.5-1.5L18 7" />
    <path d="M10 11v6M14 11v6" />
  </>,
);
export const CopyIcon = makeIcon(
  "Copy",
  <>
    <rect x="8.5" y="8.5" width="11.5" height="11.5" rx="2" />
    <path d="M15.5 8.5V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v7.5a2 2 0 0 0 2 2h2.5" />
  </>,
);
export const EyeIcon = makeIcon(
  "Eye",
  <>
    <path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z" />
    <circle cx="12" cy="12" r="3" />
  </>,
);
export const EyeOffIcon = makeIcon(
  "EyeOff",
  <>
    <path d="M10.6 5.6A9.6 9.6 0 0 1 12 5.5c6 0 9.5 6.5 9.5 6.5a16.4 16.4 0 0 1-2.6 3.4M6.6 6.6A16 16 0 0 0 2.5 12S6 18.5 12 18.5a9.3 9.3 0 0 0 5.4-1.7" />
    <path d="M9.9 9.9a3 3 0 0 0 4.2 4.2M3 3l18 18" />
  </>,
);
export const MailIcon = makeIcon(
  "Mail",
  <>
    <rect x="3" y="5" width="18" height="14" rx="2" />
    <path d="M3.5 6.5l8.5 6.5 8.5-6.5" />
  </>,
);
export const KeyIcon = makeIcon(
  "Key",
  <>
    <circle cx="8" cy="15" r="4" />
    <path d="M10.8 12.2L20 3M16.5 6.5l2.5 2.5M14 9l2 2" />
  </>,
);
export const LockIcon = makeIcon(
  "Lock",
  <>
    <rect x="4.5" y="10.5" width="15" height="10" rx="2" />
    <path d="M8 10.5V7.5a4 4 0 0 1 8 0v3" />
  </>,
);
export const UserIcon = makeIcon(
  "User",
  <>
    <circle cx="12" cy="8" r="4" />
    <path d="M4.5 20.5c1.2-3.6 4-5.5 7.5-5.5s6.3 1.9 7.5 5.5" />
  </>,
);
export const LogOutIcon = makeIcon(
  "LogOut",
  <>
    <path d="M9.5 20.5H6a2 2 0 0 1-2-2v-13a2 2 0 0 1 2-2h3.5" />
    <path d="M15.5 16.5L20 12l-4.5-4.5M20 12H9.5" />
  </>,
);
export const HomeIcon = makeIcon(
  "Home",
  <>
    <path d="M3.5 10.5L12 3.5l8.5 7" />
    <path d="M5.5 9v10.5a1 1 0 0 0 1 1h4v-6h3v6h4a1 1 0 0 0 1-1V9" />
  </>,
);
export const GridIcon = makeIcon(
  "Grid",
  <>
    <rect x="4" y="4" width="6.5" height="6.5" rx="1.5" />
    <rect x="13.5" y="4" width="6.5" height="6.5" rx="1.5" />
    <rect x="4" y="13.5" width="6.5" height="6.5" rx="1.5" />
    <rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.5" />
  </>,
);
export const ShieldIcon = makeIcon(
  "Shield",
  <>
    <path d="M12 3l7.5 3v5.5c0 4.6-3.2 8.2-7.5 9.5-4.3-1.3-7.5-4.9-7.5-9.5V6L12 3z" />
    <path d="M9 12l2 2 4-4" />
  </>,
);
export const MonitorIcon = makeIcon(
  "Monitor",
  <>
    <rect x="3" y="4" width="18" height="12.5" rx="2" />
    <path d="M8.5 20.5h7M12 16.5v4" />
  </>,
);
export const SmartphoneIcon = makeIcon(
  "Smartphone",
  <>
    <rect x="6.5" y="2.5" width="11" height="19" rx="2.5" />
    <path d="M11 18.5h2" />
  </>,
);
export const LaptopIcon = makeIcon(
  "Laptop",
  <>
    <rect x="4.5" y="5" width="15" height="10.5" rx="1.5" />
    <path d="M2.5 19h19" />
  </>,
);
export const TerminalIcon = makeIcon(
  "Terminal",
  <>
    <rect x="3" y="4" width="18" height="16" rx="2" />
    <path d="M7 9.5l3 2.5-3 2.5M12.5 15H17" />
  </>,
);
export const CodeIcon = makeIcon("Code", <path d="M8.5 7.5L4 12l4.5 4.5M15.5 7.5L20 12l-4.5 4.5M13.5 5l-3 14" />);
export const SettingsIcon = makeIcon(
  "Settings",
  <>
    <path d="M4 7h9M17 7h3M4 17h3M11 17h9" />
    <circle cx="15" cy="7" r="2" />
    <circle cx="9" cy="17" r="2" />
  </>,
);
export const AlertCircleIcon = makeIcon(
  "AlertCircle",
  <>
    <circle cx="12" cy="12" r="9" />
    <path d="M12 7.5v5.5" />
    <circle cx="12" cy="16.25" r="0.6" fill="currentColor" />
  </>,
);
export const AlertTriangleIcon = makeIcon(
  "AlertTriangle",
  <>
    <path d="M10.3 4.2L2.8 17.5A2 2 0 0 0 4.5 20.5h15a2 2 0 0 0 1.7-3L13.7 4.2a2 2 0 0 0-3.4 0z" />
    <path d="M12 9.5v4" />
    <circle cx="12" cy="16.75" r="0.6" fill="currentColor" />
  </>,
);
export const InfoIcon = makeIcon(
  "Info",
  <>
    <circle cx="12" cy="12" r="9" />
    <path d="M12 11v5.5" />
    <circle cx="12" cy="7.75" r="0.6" fill="currentColor" />
  </>,
);
export const CheckCircleIcon = makeIcon(
  "CheckCircle",
  <>
    <circle cx="12" cy="12" r="9" />
    <path d="M8.5 12.5l2.5 2.5 4.5-5" />
  </>,
);
export const SunIcon = makeIcon(
  "Sun",
  <>
    <circle cx="12" cy="12" r="4" />
    <path d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4" />
  </>,
);
export const MoonIcon = makeIcon("Moon", <path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z" />);
export const RefreshIcon = makeIcon(
  "Refresh",
  <>
    <path d="M20 11a8 8 0 0 0-14.3-4.5L4 8.5" />
    <path d="M4 4v4.5h4.5M4 13a8 8 0 0 0 14.3 4.5l1.7-2" />
    <path d="M20 20v-4.5h-4.5" />
  </>,
);
export const SearchIcon = makeIcon(
  "Search",
  <>
    <circle cx="11" cy="11" r="6.5" />
    <path d="M20 20l-4.3-4.3" />
  </>,
);
export const ClockIcon = makeIcon(
  "Clock",
  <>
    <circle cx="12" cy="12" r="9" />
    <path d="M12 7v5l3 2" />
  </>,
);
export const GlobeIcon = makeIcon(
  "Globe",
  <>
    <circle cx="12" cy="12" r="9" />
    <path d="M3 12h18M12 3c2.5 2.5 3.7 5.5 3.7 9s-1.2 6.5-3.7 9c-2.5-2.5-3.7-5.5-3.7-9S9.5 5.5 12 3z" />
  </>,
);
/* Text formatting, for Markdown editors. */
export const BoldIcon = makeIcon("Bold", <path d="M7 5h6a3.5 3.5 0 0 1 0 7H7zM7 12h7a3.5 3.5 0 0 1 0 7H7z" />);
export const ItalicIcon = makeIcon("Italic", <path d="M10 5h8M6 19h8M14.5 5l-5 14" />);
export const StrikethroughIcon = makeIcon(
  "Strikethrough",
  <path d="M4 12h16M16.5 7.5C16 6 14.4 5 12.2 5 9.6 5 7.8 6.3 7.8 8.2c0 1.4.9 2.4 2.7 3M8 16.3c.6 1.6 2.3 2.7 4.4 2.7 2.7 0 4.6-1.4 4.6-3.4 0-.9-.3-1.6-.9-2.1" />,
);
export const HeadingIcon = makeIcon("Heading", <path d="M6 4.5v15M18 4.5v15M6 12h12" />);
export const QuoteIcon = makeIcon(
  "Quote",
  <path d="M4.5 18v-4.5c0-3.5 1.5-6 4.5-7.5M4.5 13.5H9V18H4.5zM14 18v-4.5c0-3.5 1.5-6 4.5-7.5M14 13.5h4.5V18H14z" />,
);
export const ListOrderedIcon = makeIcon(
  "ListOrdered",
  <path d="M10 6.5h10M10 12h10M10 17.5h10M4 5l1.5-.5V9M4 9h3M4 14.5c0-.8.7-1.2 1.4-1.2.8 0 1.4.5 1.4 1.1 0 1.2-2.8 2-2.8 3.6h2.9" />,
);
export const ListChecksIcon = makeIcon("ListChecks", <path d="M11 6.5h9M11 12h9M11 17.5h9M3.5 6.5l1.5 1.5 3-3M3.5 12l1.5 1.5 3-3M3.5 17.5l1.5 1.5 3-3" />);
export const SquareCodeIcon = makeIcon(
  "SquareCode",
  <>
    <rect x="3.5" y="3.5" width="17" height="17" rx="2.5" />
    <path d="M10 9.5 7.5 12l2.5 2.5M14 9.5l2.5 2.5-2.5 2.5" />
  </>,
);
export const ImageIcon = makeIcon(
  "Image",
  <>
    <rect x="3.5" y="4.5" width="17" height="15" rx="2.5" />
    <circle cx="9" cy="10" r="1.75" />
    <path d="m20.5 16-4.5-4.5-8.5 8" />
  </>,
);
export const PaperclipIcon = makeIcon(
  "Paperclip",
  <path d="m20 11.5-7.8 7.8a4.75 4.75 0 0 1-6.7-6.7l7.8-7.8a3.15 3.15 0 0 1 4.5 4.5l-7.6 7.6a1.6 1.6 0 0 1-2.25-2.25l7-7" />,
);
export const ListIcon = makeIcon(
  "List",
  <>
    <path d="M9 6.5h11M9 12h11M9 17.5h11" />
    <circle cx="4.75" cy="6.5" r="0.75" fill="currentColor" />
    <circle cx="4.75" cy="12" r="0.75" fill="currentColor" />
    <circle cx="4.75" cy="17.5" r="0.75" fill="currentColor" />
  </>,
);
export const CheckSquareIcon = makeIcon(
  "CheckSquare",
  <>
    <rect x="3.5" y="3.5" width="17" height="17" rx="3" />
    <path d="M8 12.5l3 3 5-6" />
  </>,
);
export const DatabaseIcon = makeIcon(
  "Database",
  <>
    <ellipse cx="12" cy="5.5" rx="7.5" ry="2.5" />
    <path d="M4.5 5.5v13c0 1.4 3.4 2.5 7.5 2.5s7.5-1.1 7.5-2.5v-13M4.5 12c0 1.4 3.4 2.5 7.5 2.5s7.5-1.1 7.5-2.5" />
  </>,
);
export const SparklesIcon = makeIcon(
  "Sparkles",
  <>
    <path d="M10 4l1.6 4.4L16 10l-4.4 1.6L10 16l-1.6-4.4L4 10l4.4-1.6L10 4z" />
    <path d="M18 14.5l.8 2 2 .8-2 .8-.8 2-.8-2-2-.8 2-.8.8-2z" />
  </>,
);
export const LoaderIcon = makeIcon("Loader", <path d="M12 3a9 9 0 1 0 9 9" />);
export const PencilIcon = makeIcon(
  "Pencil",
  <>
    <path d="M15.5 4.5l4 4L8.5 19.5H4.5v-4L15.5 4.5z" />
    <path d="M13 7l4 4" />
  </>,
);
export const SendIcon = makeIcon("Send", <path d="M21 3L10.5 13.5M21 3l-6.5 18-4-7.5L3 9.5 21 3z" />);
export const BellIcon = makeIcon(
  "Bell",
  <>
    <path d="M6 16.5V11a6 6 0 1 1 12 0v5.5l1.5 2h-15l1.5-2z" />
    <path d="M10 20.5a2.2 2.2 0 0 0 4 0" />
  </>,
);
export const CalendarIcon = makeIcon(
  "Calendar",
  <>
    <rect x="3.5" y="5" width="17" height="15.5" rx="2.5" />
    <path d="M3.5 10h17M8 3v4M16 3v4" />
  </>,
);
export const FlagIcon = makeIcon("Flag", <path d="M5 21V4.5M5 4.5h11.5l-2 4 2 4H5" />);
export const TagIcon = makeIcon(
  "Tag",
  <>
    <path d="M3.5 12.3V4.5a1 1 0 0 1 1-1h7.8l8.2 8.2a1.5 1.5 0 0 1 0 2.1l-6.3 6.3a1.5 1.5 0 0 1-2.1 0L3.5 12.3z" />
    <circle cx="8" cy="8" r="1.3" />
  </>,
);
export const LinkIcon = makeIcon(
  "Link",
  <path d="M10 14a4 4 0 0 0 5.7 0l3.1-3.1a4 4 0 0 0-5.7-5.7L11.6 6.7M14 10a4 4 0 0 0-5.7 0l-3.1 3.1a4 4 0 0 0 5.7 5.7l1.5-1.5" />,
);
export const MessageIcon = makeIcon("Message", <path d="M4 5.5h16v11H9.5L5 20v-3.5H4v-11z" />);
export const InboxIcon = makeIcon(
  "Inbox",
  <>
    <path d="M3.5 13.5l2.6-8a1.5 1.5 0 0 1 1.4-1h9a1.5 1.5 0 0 1 1.4 1l2.6 8v5.5a1.5 1.5 0 0 1-1.5 1.5h-14A1.5 1.5 0 0 1 3.5 19v-5.5z" />
    <path d="M3.5 13.5H8l1.5 2.5h5l1.5-2.5h4.5" />
  </>,
);
export const LayersIcon = makeIcon(
  "Layers",
  <>
    <path d="M12 3.5 3.5 8 12 12.5 20.5 8z" />
    <path d="m3.5 12 8.5 4.5 8.5-4.5" />
    <path d="m3.5 16 8.5 4.5 8.5-4.5" />
  </>,
);
export const FolderIcon = makeIcon("Folder", <path d="M3.5 6.5a1.5 1.5 0 0 1 1.5-1.5h4.5l2 2.5H19a1.5 1.5 0 0 1 1.5 1.5v9.5A1.5 1.5 0 0 1 19 20H5a1.5 1.5 0 0 1-1.5-1.5v-12z" />);
export const ArchiveIcon = makeIcon(
  "Archive",
  <>
    <rect x="3" y="4" width="18" height="4.5" rx="1" />
    <path d="M5 8.5V19a1.5 1.5 0 0 0 1.5 1.5h11A1.5 1.5 0 0 0 19 19V8.5M10 12.5h4" />
  </>,
);
export const UsersIcon = makeIcon(
  "Users",
  <>
    <circle cx="9" cy="8" r="3.5" />
    <path d="M2.5 20c0-3.6 2.9-6 6.5-6s6.5 2.4 6.5 6M16 4.7a3.5 3.5 0 0 1 0 6.6M18 14.4c2.1.8 3.5 2.8 3.5 5.6" />
  </>,
);
export const UserPlusIcon = makeIcon(
  "UserPlus",
  <>
    <circle cx="10" cy="8" r="3.5" />
    <path d="M3.5 20c0-3.6 2.9-6 6.5-6s6.5 2.4 6.5 6M19 8v6M16 11h6" />
  </>,
);
export const AlarmClockIcon = makeIcon(
  "AlarmClock",
  <>
    <circle cx="12" cy="13" r="7.5" />
    <path d="M12 9.5V13l2.5 1.5M4 5.5l3-2.5M20 5.5l-3-2.5" />
  </>,
);
export const HashIcon = makeIcon("Hash", <path d="M9.5 3.5L7.5 20.5M16.5 3.5l-2 17M4 8.5h16.5M3.5 15.5H20" />);
export const CircleIcon = makeIcon("Circle", <circle cx="12" cy="12" r="8.5" />);
export const ActivityIcon = makeIcon("Activity", <path d="M3 12h4l3-7.5 4 15 3-7.5h4" />);
export const SubtasksIcon = makeIcon(
  "Subtasks",
  <>
    <path d="M5 4v11.5a2 2 0 0 0 2 2h4M5 9h6" />
    <rect x="13" y="6.5" width="7" height="5" rx="1.5" />
    <rect x="13" y="15" width="7" height="5" rx="1.5" />
  </>,
);

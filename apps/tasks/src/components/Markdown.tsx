import { Tabs, TabsContent, TabsList, TabsTrigger, Textarea, cx } from "@overbuilt/ui";
import { useMemo, useState, type KeyboardEvent } from "react";
import { renderMarkdown } from "../lib/markdown";

/** Rendered, sanitized Markdown. */
export function Markdown({ source, className }: { source: string; className?: string }) {
  const html = useMemo(() => renderMarkdown(source), [source]);
  return <div className={cx("tk-md", className)} dangerouslySetInnerHTML={{ __html: html }} />;
}

/**
 * A Markdown textarea with a preview tab. ⌘/Ctrl+Enter submits and Escape
 * cancels, when the caller handles them.
 */
export function MarkdownEditor({
  value,
  onChange,
  label,
  placeholder,
  rows = 6,
  autoFocus,
  onSubmit,
  onCancel,
  maxLength,
}: {
  value: string;
  onChange: (value: string) => void;
  label: string;
  placeholder?: string;
  rows?: number;
  autoFocus?: boolean;
  onSubmit?: () => void;
  onCancel?: () => void;
  maxLength?: number;
}) {
  const [tab, setTab] = useState("write");
  const onKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && onSubmit) {
      e.preventDefault();
      onSubmit();
    } else if (e.key === "Escape" && onCancel) {
      e.preventDefault();
      e.stopPropagation();
      onCancel();
    }
  };
  return (
    <Tabs value={tab} onValueChange={setTab} className="tk-md-editor">
      <TabsList label={`${label}: write or preview`} className="tk-md-tabs">
        <TabsTrigger value="write">Write</TabsTrigger>
        <TabsTrigger value="preview">Preview</TabsTrigger>
      </TabsList>
      <TabsContent value="write">
        <Textarea
          value={value}
          onChange={(e) => onChange(e.currentTarget.value)}
          aria-label={label}
          placeholder={placeholder}
          rows={rows}
          autoFocus={autoFocus}
          onKeyDown={onKeyDown}
          maxLength={maxLength}
        />
      </TabsContent>
      <TabsContent value="preview" className="tk-md-preview">
        {value.trim() ? <Markdown source={value} /> : <p className="tk-quiet">Nothing to preview.</p>}
      </TabsContent>
    </Tabs>
  );
}

import { StrictMode, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import "../styles.css";
import { Footer, Header, type Page } from "../components/Chrome";

/** Renders one page of the site between the shared header and footer. */
export function mount(page: Page, content: ReactNode) {
  const root = document.getElementById("root");
  if (!root) return;
  createRoot(root).render(
    <StrictMode>
      <Header page={page} />
      <main>{content}</main>
      <Footer page={page} />
    </StrictMode>,
  );
}

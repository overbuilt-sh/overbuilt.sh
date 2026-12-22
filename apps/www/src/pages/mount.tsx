import { StrictMode, useEffect, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import "../styles.css";
import { Footer, Header, type Page } from "../components/Chrome";

/** Goes to the section in the URL (/#tasks): it wasn't there yet when the browser looked. */
function ScrollToHash() {
  useEffect(() => {
    const id = window.location.hash.slice(1);
    if (id) document.getElementById(id)?.scrollIntoView();
  }, []);
  return null;
}

/** Renders one page of the site between the shared header and footer. */
export function mount(page: Page, content: ReactNode) {
  const root = document.getElementById("root");
  if (!root) return;
  createRoot(root).render(
    <StrictMode>
      <Header />
      <main>{content}</main>
      <Footer page={page} />
      <ScrollToHash />
    </StrictMode>,
  );
}
